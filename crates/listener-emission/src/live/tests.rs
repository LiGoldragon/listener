//! A recording heard while it runs, by a service of its own. A job withdrawn
//! while it is heard ends at once, while the service is still opening or while
//! it streams: its connection closes, nothing more is sent, and it is not
//! opened again. One withdrawn during its credential call connects nowhere.
use crate::{First, Hear_Data, Live_Data, SamplePosition, SegmentResult, Sound};
use futures_util::{SinkExt, StreamExt};
use listener_library::*;
use serde_json::json;
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::mpsc,
    time::{Instant, sleep, timeout, timeout_at},
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

#[derive(Debug, PartialEq)]
enum Seen {
    Connected,
    Appended,
    Closed,
    Dropped,
}

/// A service that tells what it receives on every connection. It holds back
/// its acknowledgement of the session for `hold`, the way a slow service does.
async fn service(hold: Duration) -> (String, mpsc::UnboundedReceiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}", listener.local_addr().unwrap());
    let (seen, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let seen = seen.clone();
            tokio::spawn(async move {
                let _ = seen.send(Seen::Connected);
                let Ok(mut socket) = accept_async(stream).await else {
                    let _ = seen.send(Seen::Dropped);
                    return;
                };
                let answer_at = Instant::now() + hold;
                let mut answered = false;
                loop {
                    let next = if answered {
                        socket.next().await
                    } else {
                        match timeout_at(answer_at, socket.next()).await {
                            Ok(next) => next,
                            Err(_) => {
                                let updated = json!({"type": "session.updated", "session": {"type": "transcription"}});
                                let _ = socket.send(Message::Text(updated.to_string())).await;
                                answered = true;
                                continue;
                            }
                        }
                    };
                    match next {
                        Some(Ok(Message::Text(text)))
                            if text.contains("input_audio_buffer.append") =>
                        {
                            let _ = seen.send(Seen::Appended);
                        }
                        Some(Ok(Message::Close(_))) => {
                            let _ = seen.send(Seen::Closed);
                            return;
                        }
                        Some(Ok(_)) => {}
                        Some(Err(_)) | None => {
                            let _ = seen.send(Seen::Dropped);
                            return;
                        }
                    }
                }
            });
        }
    });
    (address, receiver)
}

fn loud(samples: usize) -> Vec<u8> {
    (0..samples)
        .flat_map(|_| 0.5f32.to_le_bytes())
        .collect::<Vec<_>>()
}

fn directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

/// The whole of the job `job` in `directory`, sent in chunks of `chunk`
/// milliseconds. Its credential program is called with the secret entry as
/// its one argument: `echo` answers with it at once.
fn listening(
    directory: &Path,
    address: String,
    program: &str,
    entry: &str,
    reopenings: i64,
    chunk: i64,
) -> Hear_Data {
    let streaming = Streaming {
        sample_rate: SampleRate(16000),
        chunk: Chunk(Milliseconds(chunk)),
        shortest: Shortest(Milliseconds(100)),
    };
    Hear_Data {
        program: Program(program.into()),
        sound: Sound::Live(Live_Data {
            live_location: LiveLocation {
                directory: Directory(directory.to_string_lossy().into_owned()),
                job_id: JobId("job".into()),
            },
            live_format: LiveFormat {
                sample_rate: SampleRate(16000),
                channels: Channels::Mono,
            },
            // The stall is far off: only the withdrawal can end the hearing.
            stall: Stall(Seconds(60)),
        }),
        backend: Backend {
            backend_name: BackendName("fixture".into()),
            protocol: Protocol::OpenAiRealtimeTranscription(streaming),
            service_address: ServiceAddress(address),
            model_name: ModelName("model".into()),
            secret_entry: SecretEntry(entry.into()),
            language: Language(String::new()),
            instruction: Instruction(String::new()),
            timeout: Timeout(Seconds(10)),
        },
        term_vector: vec![],
        segmenting: Segmenting {
            quiet: Quiet(Decibels(-40)),
            pause: Pause(Milliseconds(500)),
            longest: Longest(Seconds(30)),
            joiner: Joiner(Text(" ".into())),
        },
        reopenings: Reopenings(reopenings),
        segment_result_vector: vec![SegmentResult::Remaining(SamplePosition {
            sample_rate: SampleRate(16000),
            first: First(0),
        })],
    }
}

/// The job's sound, made as its recorder makes it before the job is heard.
fn sound(directory: &Path, bytes: &[u8]) -> (PathBuf, std::fs::File) {
    let pcm = directory.join("job.pcm");
    let mut writer = std::fs::File::create(&pcm).unwrap();
    writer.write_all(bytes).unwrap();
    (pcm, writer)
}

async fn nothing_more(seen: &mut mpsc::UnboundedReceiver<Seen>) {
    sleep(Duration::from_millis(500)).await;
    assert!(seen.try_recv().is_err(), "nothing more reached the service");
}

#[tokio::test]
async fn a_withdrawn_stream_closes_its_connection_and_sends_no_more_sound() {
    let (address, mut seen) = service(Duration::ZERO).await;
    let directory = directory("streaming");
    let request = listening(&directory, address, "echo", "entry", 2, 100);
    // 100 ms of sound at 16 kHz, three times.
    let (pcm, mut writer) = sound(&directory, &loud(3 * 1600));
    let hearing = tokio::task::spawn_blocking(move || request.hear());
    assert_eq!(
        timeout(Duration::from_secs(5), seen.recv()).await.unwrap(),
        Some(Seen::Connected)
    );
    for _ in 0..3 {
        assert_eq!(
            timeout(Duration::from_secs(5), seen.recv()).await.unwrap(),
            Some(Seen::Appended)
        );
    }
    // The job is cancelled: the sound is erased, and the writer, not yet
    // stopped, goes on writing.
    std::fs::remove_file(&pcm).unwrap();
    sleep(Duration::from_millis(400)).await;
    writer.write_all(&loud(3 * 1600)).unwrap();
    let ended = timeout(Duration::from_secs(1), hearing)
        .await
        .expect("the hearing ended without waiting out the stall")
        .unwrap();
    assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
    assert_eq!(
        timeout(Duration::from_secs(1), seen.recv()).await.unwrap(),
        Some(Seen::Dropped)
    );
    nothing_more(&mut seen).await;
    std::fs::remove_dir_all(&directory).unwrap();
}

/// The service would acknowledge the session only after five seconds. The
/// withdrawal is seen when it happens, whatever the chunk.
async fn withdrawn_while_the_service_is_still_opening(name: &str, chunk: i64) {
    let (address, mut seen) = service(Duration::from_secs(5)).await;
    let directory = directory(name);
    let request = listening(&directory, address, "echo", "entry", 2, chunk);
    let (pcm, _writer) = sound(&directory, &loud(1600));
    let hearing = tokio::task::spawn_blocking(move || request.hear());
    assert_eq!(
        timeout(Duration::from_secs(5), seen.recv()).await.unwrap(),
        Some(Seen::Connected)
    );
    sleep(Duration::from_millis(300)).await;
    let cancelled = Instant::now();
    std::fs::remove_file(&pcm).unwrap();
    let ended = timeout(Duration::from_secs(1), hearing)
        .await
        .expect("the hearing ended before the service answered")
        .unwrap();
    assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
    assert_eq!(
        timeout(Duration::from_secs(1), seen.recv()).await.unwrap(),
        Some(Seen::Dropped),
        "the connection closed while the service was still opening"
    );
    assert!(cancelled.elapsed() < Duration::from_secs(1));
    // No sound, and no second connection, though two reopenings were allowed.
    nothing_more(&mut seen).await;
    std::fs::remove_dir_all(&directory).unwrap();
}

#[tokio::test]
async fn a_job_withdrawn_while_the_service_is_still_opening_closes_at_once() {
    withdrawn_while_the_service_is_still_opening("opening", 100).await;
}

#[tokio::test]
async fn a_job_withdrawn_while_opening_closes_at_once_with_ten_second_chunks() {
    withdrawn_while_the_service_is_still_opening("opening-long", 10_000).await;
}

#[tokio::test]
async fn a_job_withdrawn_during_its_credential_call_connects_nowhere() {
    let (address, mut seen) = service(Duration::ZERO).await;
    let directory = directory("credential");
    let slow = directory.join("slow");
    std::fs::write(&slow, "sleep 1; echo key").unwrap();
    let request = listening(&directory, address, "sh", slow.to_str().unwrap(), 2, 100);
    let (pcm, _writer) = sound(&directory, &loud(1600));
    let hearing = tokio::task::spawn_blocking(move || request.hear());
    sleep(Duration::from_millis(300)).await;
    std::fs::remove_file(&pcm).unwrap();
    let ended = timeout(Duration::from_secs(3), hearing)
        .await
        .expect("the hearing ended with its credential call")
        .unwrap();
    assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
    nothing_more(&mut seen).await;
    std::fs::remove_dir_all(&directory).unwrap();
}
