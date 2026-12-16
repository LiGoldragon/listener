/* Pulse owns microphone events. This worker owns their queue, one Ogg Opus file,
 * the job's levels, and, when asked, the job's live stream. Disk writes and syncs are handed to
 * one writer thread per file, so the Pulse mainloop never waits on storage. */
#define _POSIX_C_SOURCE 200809L
#include "recording.h"
#include <errno.h>
#include <limits.h>
#include <ogg/ogg.h>
#include <opus.h>
#include <pthread.h>
#include <pulse/pulseaudio.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <unistd.h>

/* One file's ordered writer. Sync requests made while a sync is in progress
 * coalesce; all bytes handed before the request are durable when it completes. */
typedef struct {
    int fd;
    bool started;
    pthread_t thread;
    pthread_mutex_t lock;
    pthread_cond_t handed_in;
    unsigned char *bytes;
    size_t length;
    size_t capacity;
    unsigned char *spare;
    size_t spare_capacity;
    bool sync_wanted;
    bool closing;
    bool failed;
    uint64_t handed;
    uint64_t written;
    uint64_t durable;
    pa_mainloop *woken;
} spool;

typedef struct {
    const listener_capture *setting;
    int control;
    spool audio;
    spool live;
    bool live_failed;
    pa_mainloop *loop;
    pa_context *context;
    pa_stream *stream;
    pa_io_event *stop_event;
    OpusEncoder *encoder;
    ogg_stream_state ogg;
    bool ogg_initialized;
    bool stopped;
    bool ready;
    bool began;
    uint64_t headers_end;
    int failure;
    int lookahead;
    float *queue;
    size_t samples;
    size_t capacity;
    int64_t granule;
    int64_t source_samples;
    int64_t packet_number;
    uint32_t page_packets;
    uint8_t pending_packet[1275 * 3 + 7];
    long pending_bytes;
    int64_t pending_granule;
    int level;
    float level_peak;
    uint32_t level_counted;
} capture;

/* A Level is the loudest sample of one interval, in thousandths of full scale. */
#define LISTENER_LEVEL_FULL_SCALE 1000.0f

static bool write_all(int fd, const unsigned char *buffer, size_t bytes) {
    while (bytes != 0) {
        ssize_t count = write(fd, buffer, bytes);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) return false;
        buffer += count;
        bytes -= (size_t)count;
    }
    return true;
}

static void little(unsigned char *target, uint32_t value, unsigned bytes) {
    for (unsigned index = 0; index < bytes; ++index) {
        target[index] = (uint8_t)(value >> (index * 8));
    }
}

static void *spooling(void *data) {
    spool *file = data;
    pthread_mutex_lock(&file->lock);
    for (;;) {
        while (file->length == 0 && !file->sync_wanted && !file->closing) {
            pthread_cond_wait(&file->handed_in, &file->lock);
        }
        if (file->length == 0 && !file->sync_wanted) break;
        unsigned char *bytes = file->bytes;
        size_t length = file->length, capacity = file->capacity;
        bool sync = file->sync_wanted;
        file->bytes = file->spare;
        file->capacity = file->spare_capacity;
        file->length = 0;
        file->sync_wanted = false;
        pthread_mutex_unlock(&file->lock);
        bool written = write_all(file->fd, bytes, length) && (!sync || fdatasync(file->fd) == 0);
        pthread_mutex_lock(&file->lock);
        file->spare = bytes;
        file->spare_capacity = capacity;
        if (written) {
            file->written += length;
            if (sync) file->durable = file->written;
        } else {
            file->failed = true;
        }
        if (file->woken && (sync || !written)) pa_mainloop_wakeup(file->woken);
        if (!written) break;
    }
    pthread_mutex_unlock(&file->lock);
    return NULL;
}

/* woken, when given, is woken each time the writer syncs or fails. */
static bool spool_start(spool *file, int fd, pa_mainloop *woken) {
    file->fd = fd;
    file->woken = woken;
    if (pthread_mutex_init(&file->lock, NULL) != 0) return false;
    if (pthread_cond_init(&file->handed_in, NULL) != 0) {
        pthread_mutex_destroy(&file->lock);
        return false;
    }
    if (pthread_create(&file->thread, NULL, spooling, file) != 0) {
        pthread_cond_destroy(&file->handed_in);
        pthread_mutex_destroy(&file->lock);
        return false;
    }
    file->started = true;
    return true;
}

/* Hands bytes to the writer, and a sync after them when asked; no bytes with a
 * sync is a sync alone. False once the file is known to miss bytes. */
static bool spool_put(spool *file, const void *bytes, size_t length, bool sync) {
    pthread_mutex_lock(&file->lock);
    if (!file->failed && file->capacity - file->length < length) {
        size_t capacity = file->capacity != 0 ? file->capacity : 4096;
        while (capacity - file->length < length && capacity <= SIZE_MAX / 2) capacity *= 2;
        unsigned char *grown = capacity - file->length < length ? NULL : realloc(file->bytes, capacity);
        if (grown) {
            file->bytes = grown;
            file->capacity = capacity;
        } else {
            file->failed = true;
        }
    }
    bool kept = !file->failed;
    if (kept) {
        if (length != 0) memcpy(file->bytes + file->length, bytes, length);
        file->length += length;
        file->handed += length;
        file->sync_wanted = file->sync_wanted || sync;
        pthread_cond_signal(&file->handed_in);
    }
    pthread_mutex_unlock(&file->lock);
    return kept;
}

/* The bytes written and synced so far. */
static uint64_t spool_durable(spool *file) {
    pthread_mutex_lock(&file->lock);
    uint64_t durable = file->durable;
    pthread_mutex_unlock(&file->lock);
    return durable;
}

static bool spool_whole(spool *file) {
    pthread_mutex_lock(&file->lock);
    bool whole = !file->failed;
    pthread_mutex_unlock(&file->lock);
    return whole;
}

/* Ends the writer once every byte handed in is written, synced after if asked:
 * whether the file holds them all. A spool closed or never started answers at once. */
static bool spool_close(spool *file, bool sync) {
    if (!file->started) return !file->failed;
    pthread_mutex_lock(&file->lock);
    file->closing = true;
    file->sync_wanted = file->sync_wanted || sync;
    pthread_cond_signal(&file->handed_in);
    pthread_mutex_unlock(&file->lock);
    pthread_join(file->thread, NULL);
    file->started = false;
    pthread_cond_destroy(&file->handed_in);
    pthread_mutex_destroy(&file->lock);
    free(file->bytes);
    free(file->spare);
    file->bytes = file->spare = NULL;
    return !file->failed;
}

static bool pages(capture *recording, bool flush) {
    ogg_page page;
    int result;
    bool sync = recording->setting->sync_each_page;
    while ((result = flush ? ogg_stream_flush(&recording->ogg, &page)
                          : ogg_stream_pageout(&recording->ogg, &page)) > 0) {
        if (!spool_put(&recording->audio, page.header, (size_t)page.header_len, false)
                || !spool_put(&recording->audio, page.body, (size_t)page.body_len, sync)) {
            recording->failure = LISTENER_FILE;
            return false;
        }
    }
    return result == 0;
}

static bool packet(capture *recording, unsigned char *bytes, long length, int64_t granule,
                   bool first, bool last, bool page_break) {
    ogg_packet packet = {
        .packet = bytes, .bytes = length, .b_o_s = first, .e_o_s = last,
        .granulepos = granule, .packetno = recording->packet_number++,
    };
    if (ogg_stream_packetin(&recording->ogg, &packet) != 0) {
        recording->failure = LISTENER_ENCODER;
        return false;
    }
    return pages(recording, page_break);
}

static bool headers(capture *recording) {
    unsigned char head[19] = "OpusHead";
    unsigned char tags[16] = "OpusTags";
    head[8] = 1;
    head[9] = (uint8_t)recording->setting->channels;
    little(head + 10, (uint32_t)recording->lookahead * (48000 / recording->setting->sample_rate), 2);
    little(head + 12, recording->setting->sample_rate, 4);
    return packet(recording, head, sizeof(head), 0, true, false, true)
        && packet(recording, tags, sizeof(tags), 0, false, false, true);
}

static bool emit_pending(capture *recording, bool last, int64_t granule) {
    if (recording->pending_bytes == 0) return true;
    bool boundary = ++recording->page_packets >= recording->setting->page_packets;
    if (boundary) recording->page_packets = 0;
    return packet(recording, recording->pending_packet, recording->pending_bytes, granule,
                  false, last, boundary || last);
}

static bool encode(capture *recording, const float *samples) {
    if (!emit_pending(recording, false, recording->pending_granule)) return false;
    int encoded = opus_encode_float(recording->encoder, samples, recording->setting->frame_samples,
                                    recording->pending_packet, sizeof(recording->pending_packet));
    if (encoded <= 0) {
        recording->failure = LISTENER_ENCODER;
        return false;
    }
    recording->granule += (int64_t)recording->setting->frame_samples *
        (48000 / recording->setting->sample_rate);
    recording->pending_bytes = encoded;
    recording->pending_granule = recording->granule;
    return true;
}

static bool encode_ready(capture *recording) {
    size_t frame = (size_t)recording->setting->frame_samples * (size_t)recording->setting->channels;
    size_t encoded = 0;
    while (recording->samples - encoded >= frame) {
        if (!encode(recording, recording->queue + encoded)) return false;
        encoded += frame;
    }
    recording->samples -= encoded;
    memmove(recording->queue, recording->queue + encoded, recording->samples * sizeof(float));
    return true;
}

static bool finish(capture *recording) {
    if (!encode_ready(recording)) return false;
    size_t channels = (size_t)recording->setting->channels;
    size_t frame = (size_t)recording->setting->frame_samples * channels;
    memset(recording->queue + recording->samples, 0, (frame - recording->samples) * sizeof(float));
    int64_t granule = (recording->source_samples + recording->lookahead) *
        (48000 / recording->setting->sample_rate);
    if (recording->pending_bytes == 0 || recording->granule < granule) {
        if (!encode(recording, recording->queue)) return false;
        memset(recording->queue, 0, frame * sizeof(float));
        while (recording->granule < granule) {
            if (!encode(recording, recording->queue)) return false;
        }
    }
    if (!emit_pending(recording, true, granule)) return false;
    if (!spool_close(&recording->audio, true)) {
        recording->failure = LISTENER_FILE;
        return false;
    }
    return true;
}

/* Live samples use the specified little-endian f32 layout. A failed raw write
 * ends only this stream; kept Opus capture continues. */
static void write_live(capture *recording, const float *samples, size_t count) {
    if (!recording->live.started || recording->live_failed || count == 0) return;
#if __BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__
    if (!spool_put(&recording->live, samples, count * sizeof(float), false)) {
        recording->live_failed = true;
    }
#else
    for (size_t i = 0; i < count && !recording->live_failed; ++i) {
        uint32_t bits;
        unsigned char le[sizeof(float)];
        memcpy(&bits, samples + i, sizeof bits);
        little(le, bits, sizeof le);
        if (!spool_put(&recording->live, le, sizeof le, false)) recording->live_failed = true;
    }
#endif
}

/* Each level is one datagram, a little-endian 32-bit Level. A reader that is
 * behind loses levels; the Pulse mainloop never waits on it. */
static void emit_level(capture *recording) {
    float peak = recording->level_peak < 1.0f ? recording->level_peak : 1.0f;
    unsigned char bytes[4];
    little(bytes, (uint32_t)(int32_t)(peak * LISTENER_LEVEL_FULL_SCALE + 0.5f), sizeof bytes);
    if (recording->level >= 0) {
        (void)send(recording->level, bytes, sizeof bytes, MSG_DONTWAIT | MSG_NOSIGNAL);
    }
    recording->level_peak = 0.0f;
    recording->level_counted = 0;
}

/* Samples arrive whole frames at a time; a gap is measured as the silence it became. */
static void measure(capture *recording, const float *samples, size_t count) {
    size_t channels = (size_t)recording->setting->channels;
    for (size_t index = 0; index < count; ++index) {
        float magnitude = samples[index] < 0.0f ? -samples[index] : samples[index];
        if (magnitude > recording->level_peak) recording->level_peak = magnitude;
        if ((index + 1) % channels == 0
            && ++recording->level_counted >= recording->setting->level_frames) {
            emit_level(recording);
        }
    }
}

static void append(capture *recording, const void *data, size_t count) {
    size_t channels = (size_t)recording->setting->channels;
    if (count % channels != 0 || (data == NULL && recording->setting->interrupt_on_gap)) {
        recording->failure = LISTENER_GAP;
        return;
    }
    /* The queue is bounded. An oversized Pulse fragment is drained by frames. */
    const unsigned char *bytes = data;
    while (count != 0) {
        if (recording->samples == recording->capacity && !encode_ready(recording)) return;
        size_t remaining = recording->capacity - recording->samples;
        size_t batch = count < remaining ? count : remaining;
        float *target = recording->queue + recording->samples;
        if (bytes != NULL) {
            memcpy(target, bytes, batch * sizeof(float));
            bytes += batch * sizeof(float);
        } else {
            memset(target, 0, batch * sizeof(float));
        }
        /* Gaps have already become silence. Encoder padding is not source audio. */
        write_live(recording, target, batch);
        measure(recording, target, batch);
        recording->samples += batch;
        recording->source_samples += (int64_t)(batch / channels);
        count -= batch;
    }
}

static void readable(pa_stream *stream, size_t bytes, void *data) {
    (void)bytes;
    capture *recording = data;
    if (!recording->ready || recording->failure != 0) return;
    for (;;) {
        const void *samples;
        size_t size;
        if (pa_stream_peek(stream, &samples, &size) != 0) {
            recording->failure = LISTENER_MICROPHONE;
            return;
        }
        if (size == 0) return;
        if (size % sizeof(float) == 0) append(recording, samples, size / sizeof(float));
        else recording->failure = LISTENER_GAP;
        if (pa_stream_drop(stream) != 0 && recording->failure == 0) {
            recording->failure = LISTENER_MICROPHONE;
        }
        if (recording->failure != 0) return;
    }
}

static void stream_state(pa_stream *stream, void *data) {
    capture *recording = data;
    switch (pa_stream_get_state(stream)) {
        case PA_STREAM_FAILED:
        case PA_STREAM_TERMINATED: recording->failure = LISTENER_MICROPHONE; break;
        default: break;
    }
}

static void context_state(pa_context *context, void *data) {
    capture *recording = data;
    switch (pa_context_get_state(context)) {
        case PA_CONTEXT_READY: {
            const listener_capture *setting = recording->setting;
            pa_sample_spec spec = {
                .format = PA_SAMPLE_FLOAT32NE, .rate = setting->sample_rate,
                .channels = (uint8_t)setting->channels,
            };
            pa_buffer_attr buffering = {
                .maxlength = setting->buffer_bytes, .tlength = UINT32_MAX, .prebuf = UINT32_MAX,
                .minreq = UINT32_MAX, .fragsize = setting->fragment_bytes,
            };
            pa_proplist *properties = pa_proplist_new();
            if (!properties) { recording->failure = LISTENER_MICROPHONE; break; }
            pa_proplist_sets(properties, "node.dont-fallback", "true");
            recording->stream = pa_stream_new_with_proplist(context, setting->application_name, &spec, NULL, properties);
            pa_proplist_free(properties);
            if (!recording->stream) {
                recording->failure = LISTENER_MICROPHONE;
                return;
            }
            pa_stream_set_state_callback(recording->stream, stream_state, recording);
            pa_stream_set_read_callback(recording->stream, readable, recording);
            if (pa_stream_connect_record(recording->stream, setting->source, &buffering,
                                         PA_STREAM_ADJUST_LATENCY | PA_STREAM_DONT_MOVE) < 0) {
                recording->failure = LISTENER_MICROPHONE;
            }
            break;
        }
        case PA_CONTEXT_FAILED:
        case PA_CONTEXT_TERMINATED: recording->failure = LISTENER_MICROPHONE; break;
        default: break;
    }
}

static void stopping(pa_mainloop_api *api, pa_io_event *event, int fd, pa_io_event_flags_t flags,
                     void *data) {
    (void)api;
    (void)event;
    (void)fd;
    (void)flags;
    ((capture *)data)->stopped = true;
}

static bool encoder(capture *recording) {
    static const int application[] = {OPUS_APPLICATION_VOIP, OPUS_APPLICATION_AUDIO, OPUS_APPLICATION_RESTRICTED_LOWDELAY};
    static const int signal[] = {OPUS_AUTO, OPUS_SIGNAL_VOICE, OPUS_SIGNAL_MUSIC};
    static const int bandwidth[] = {OPUS_AUTO, OPUS_BANDWIDTH_NARROWBAND, OPUS_BANDWIDTH_MEDIUMBAND,
                                   OPUS_BANDWIDTH_WIDEBAND, OPUS_BANDWIDTH_SUPERWIDEBAND, OPUS_BANDWIDTH_FULLBAND};
    const listener_capture *setting = recording->setting;
    int result;
    recording->encoder = opus_encoder_create((opus_int32)setting->sample_rate, setting->channels,
                                              application[setting->opus_application], &result);
    if (result != OPUS_OK || !recording->encoder) return false;
    return opus_encoder_ctl(recording->encoder, OPUS_SET_BITRATE(setting->bitrate)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_VBR(setting->bitrate_control != 0)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_VBR_CONSTRAINT(setting->bitrate_control == 2)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_COMPLEXITY(setting->complexity)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_SIGNAL(signal[setting->signal])) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_BANDWIDTH(bandwidth[setting->bandwidth])) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_DTX(setting->discontinuous_transmission)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_INBAND_FEC(setting->forward_error_correction)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_SET_PACKET_LOSS_PERC(setting->packet_loss)) == OPUS_OK
        && opus_encoder_ctl(recording->encoder, OPUS_GET_LOOKAHEAD(&recording->lookahead)) == OPUS_OK;
}

static int serve(capture *recording) {
    const listener_capture *setting = recording->setting;
    size_t frame = (size_t)setting->frame_samples * (size_t)setting->channels;
    if (frame == 0 || setting->pending_frames > SIZE_MAX / (frame * sizeof(float))) return LISTENER_ENCODER;
    recording->capacity = setting->pending_frames * frame;
    recording->queue = calloc(recording->capacity, sizeof(float));
    if (!recording->queue || !encoder(recording)) return LISTENER_ENCODER;
    if (ogg_stream_init(&recording->ogg, setting->serial) != 0) return LISTENER_ENCODER;
    recording->ogg_initialized = true;
    recording->loop = pa_mainloop_new();
    if (!recording->loop) return LISTENER_MICROPHONE;
    if (!spool_start(&recording->audio, recording->audio.fd, recording->loop)) {
        return LISTENER_FILE;
    }
    if (recording->live.fd >= 0 && !spool_start(&recording->live, recording->live.fd, NULL)) {
        recording->live_failed = true;
    }
    pa_mainloop_api *api = pa_mainloop_get_api(recording->loop);
    recording->stop_event = api->io_new(api, recording->control,
                                        PA_IO_EVENT_INPUT | PA_IO_EVENT_HANGUP | PA_IO_EVENT_ERROR,
                                        stopping, recording);
    recording->context = pa_context_new(api, setting->application_name);
    if (!recording->stop_event || !recording->context) return LISTENER_MICROPHONE;
    pa_context_set_state_callback(recording->context, context_state, recording);
    if (pa_context_connect(recording->context, setting->server, PA_CONTEXT_NOAUTOSPAWN, NULL) < 0)
        return LISTENER_MICROPHONE;
    while (!recording->stopped && recording->failure == 0) {
        if (pa_mainloop_iterate(recording->loop, 1, NULL) < 0) {
            recording->failure = LISTENER_MICROPHONE;
            break;
        }
        if (recording->failure != 0) break;
        if (!recording->ready && recording->stream
            && pa_stream_get_state(recording->stream) == PA_STREAM_READY) {
            /* Refuse any server-side fallback or move even if the server did
             * not honor the stream properties. */
            if (setting->source && (!pa_stream_get_device_name(recording->stream)
                || strcmp(setting->source, pa_stream_get_device_name(recording->stream)) != 0)) {
                recording->failure = LISTENER_MICROPHONE;
                break;
            }
            if (!headers(recording)) break;
            if (!spool_put(&recording->audio, NULL, 0, true)) {
                recording->failure = LISTENER_FILE;
                break;
            }
            recording->headers_end = recording->audio.handed;
            recording->ready = true;
            readable(recording->stream, 0, recording);
        }
        if (recording->ready && !spool_whole(&recording->audio)) {
            recording->failure = LISTENER_FILE;
            break;
        }
        if (recording->ready && !recording->began
            && spool_durable(&recording->audio) >= recording->headers_end) {
            unsigned char begun = LISTENER_STOPPED;
            if (send(recording->control, &begun, 1, MSG_NOSIGNAL) != 1) {
                recording->failure = LISTENER_MICROPHONE;
                break;
            }
            recording->began = true;
        }
        if (recording->ready && !encode_ready(recording)) break;
    }
    int interruption = recording->failure;
    if (recording->ready && interruption != LISTENER_FILE && interruption != LISTENER_ENCODER) {
        if (!finish(recording)) return recording->failure;
    }
    return recording->began ? interruption : (interruption == 0 ? LISTENER_MICROPHONE : interruption);
}

int listener_record(const listener_capture *setting, int control, int audio, int *live, int level) {
    capture recording = {.setting = setting, .control = control,
                         .audio = {.fd = audio}, .live = {.fd = *live}, .level = level};
    int result = serve(&recording);
    /* Both writers finish before Rust closes the descriptors or writes the end
     * marker. A broken live writer is reported through the existing fd flag. */
    if (!spool_close(&recording.live, false)) recording.live_failed = true;
    (void)spool_close(&recording.audio, false);
    if (recording.live_failed) *live = -1;
    if (!recording.began) {
        unsigned char refusal = (unsigned char)result;
        (void)send(control, &refusal, 1, MSG_NOSIGNAL);
    }
    if (recording.stop_event) pa_mainloop_get_api(recording.loop)->io_free(recording.stop_event);
    if (recording.stream) pa_stream_unref(recording.stream);
    if (recording.context) pa_context_unref(recording.context);
    if (recording.loop) pa_mainloop_free(recording.loop);
    if (recording.ogg_initialized) ogg_stream_clear(&recording.ogg);
    if (recording.encoder) opus_encoder_destroy(recording.encoder);
    free(recording.queue);
    return result;
}

/* Finish a partial capture at its last complete page. The packet boundary
 * is checked independently of the writer's shutdown path. */
int listener_recover_audio(int audio) {
    ogg_sync_state sync;
    if (ogg_sync_init(&sync) != 0) return LISTENER_ENCODER;
    ogg_page page;
    off_t offset = 0, header_offset = 0, end = 0;
    unsigned char header[282];
    unsigned char *body = NULL;
    size_t header_bytes = 0, body_bytes = 0;
    int result = LISTENER_FILE;
    for (;;) {
        long read_page = ogg_sync_pageseek(&sync, &page);
        if (read_page > 0) {
            /* A job has one contiguous logical stream, written by this recorder. */
            if (page.header_len < 27 || (size_t)page.header_len > sizeof(header)) goto done;
            if ((page.header[5] & 4) != 0) {
                off_t eos_end = offset + read_page;
                struct stat status;
                if (fstat(audio, &status) != 0
                    || (status.st_size > eos_end && ftruncate(audio, eos_end) != 0)
                    || fdatasync(audio) != 0) goto done;
                result = LISTENER_STOPPED;
                goto done;
            }
            size_t segments = page.header[26];
            if (segments != 0 && page.header[26 + segments] < 255 && ogg_page_granulepos(&page) > 0) {
                unsigned char *replacement = realloc(body, (size_t)page.body_len);
                if (!replacement) goto done;
                body = replacement;
                memcpy(body, page.body, (size_t)page.body_len);
                memcpy(header, page.header, (size_t)page.header_len);
                header_bytes = (size_t)page.header_len;
                body_bytes = (size_t)page.body_len;
                header_offset = offset;
                end = offset + read_page;
            }
            offset += read_page;
            continue;
        }
        if (read_page < 0) break;
        char *buffer = ogg_sync_buffer(&sync, 4096);
        if (!buffer) goto done;
        ssize_t count = read(audio, buffer, 4096);
        if (count < 0 && errno == EINTR) continue;
        if (count < 0) goto done;
        if (count == 0) break;
        if (ogg_sync_wrote(&sync, count) != 0) goto done;
    }
    if (end == 0) goto done;
    header[5] |= 4;
    page = (ogg_page){.header = header, .header_len = (long)header_bytes,
                      .body = body, .body_len = (long)body_bytes};
    ogg_page_checksum_set(&page);
    if (lseek(audio, header_offset, SEEK_SET) < 0 || !write_all(audio, header, header_bytes)
        || ftruncate(audio, end) != 0 || fdatasync(audio) != 0) goto done;
    result = LISTENER_STOPPED;
done:
    free(body);
    ogg_sync_clear(&sync);
    return result;
}
