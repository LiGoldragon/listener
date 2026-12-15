//! A live session against a service of its own: a stream withdrawn under the
//! reader ends the session at once, with a close frame, and no more sound is
//! sent.
use super::{Configuration, Source, run};
use futures_util::{SinkExt, StreamExt};
use listener_library::*;
use serde_json::json;
use std::{io::Write, time::Duration};
use tokio::{net::TcpListener, sync::mpsc, time::timeout};
use tokio_tungstenite::{accept_async, tungstenite::Message};

#[derive(Debug, PartialEq)]
enum Seen {
    Appended,
    Closed,
    Dropped,
}

/// A service that accepts one session, and tells what it receives.
async fn service() -> (String, mpsc::UnboundedReceiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}", listener.local_addr().unwrap());
    let (seen, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut socket = accept_async(stream).await.unwrap();
        let _session_update = socket.next().await;
        let updated = json!({"type": "session.updated", "session": {"type": "transcription"}});
        socket
            .send(Message::Text(updated.to_string()))
            .await
            .unwrap();
        loop {
            let _ = match socket.next().await {
                Some(Ok(Message::Text(text))) if text.contains("input_audio_buffer.append") => {
                    seen.send(Seen::Appended)
                }
                Some(Ok(Message::Close(_))) => {
                    let _ = seen.send(Seen::Closed);
                    return;
                }
                Some(Ok(_)) => continue,
                Some(Err(_)) | None => {
                    let _ = seen.send(Seen::Dropped);
                    return;
                }
            };
        }
    });
    (address, receiver)
}

fn loud(samples: usize) -> Vec<u8> {
    (0..samples)
        .flat_map(|_| 0.5f32.to_le_bytes())
        .collect::<Vec<_>>()
}

#[tokio::test]
async fn a_withdrawn_stream_closes_its_session_and_sends_no_more_sound() {
    let (address, mut seen) = service().await;
    let directory = std::env::temp_dir().join(format!("live-withdrawn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let pcm = directory.join("job.pcm");
    let mut writer = std::fs::File::create(&pcm).unwrap();
    // 100 ms of sound at 16 kHz, three times.
    writer.write_all(&loud(3 * 1600)).unwrap();
    let streaming = Streaming {
        sample_rate: SampleRate(16000),
        chunk: Chunk(Milliseconds(100)),
        shortest: Shortest(Milliseconds(100)),
    };
    let configuration = Configuration {
        backend: Backend {
            backend_name: BackendName("fixture".into()),
            protocol: Protocol::OpenAiRealtimeTranscription(streaming.clone()),
            service_address: ServiceAddress(address),
            model_name: ModelName("model".into()),
            secret_entry: SecretEntry("entry".into()),
            language: Language(String::new()),
            instruction: Instruction(String::new()),
            timeout: Timeout(Seconds(10)),
        },
        streaming,
        terms: vec![],
        segmenting: Segmenting {
            quiet: Quiet(Decibels(-40)),
            pause: Pause(Milliseconds(500)),
            longest: Longest(Seconds(30)),
            joiner: Joiner(Text(" ".into())),
        },
        reopenings: 0,
        start: None,
    };
    let source = Source::Growing {
        pcm: pcm.clone(),
        end: directory.join("job.end"),
        format: LiveFormat {
            sample_rate: SampleRate(16000),
            channels: Channels::Mono,
        },
        // The stall is far off: only the withdrawal can end the session.
        stall: Duration::from_secs(60),
        read_bytes: 1600 * 4,
    };
    let session = tokio::spawn(run(source, configuration, "key".into()));
    for _ in 0..3 {
        assert_eq!(
            timeout(Duration::from_secs(5), seen.recv()).await.unwrap(),
            Some(Seen::Appended)
        );
    }
    // The job is cancelled: the sound is erased, and the writer, not yet
    // stopped, goes on writing.
    std::fs::remove_file(&pcm).unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    writer.write_all(&loud(3 * 1600)).unwrap();
    let ended = timeout(Duration::from_secs(3), session)
        .await
        .expect("the session ended without waiting out the stall")
        .unwrap();
    assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
    assert_eq!(
        timeout(Duration::from_secs(3), seen.recv()).await.unwrap(),
        Some(Seen::Closed)
    );
    assert_eq!(seen.recv().await, None, "no sound was sent after it");
    std::fs::remove_dir_all(&directory).unwrap();
}
