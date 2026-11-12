#ifndef KSL_MINIAUDIO_SHIM_H
#define KSL_MINIAUDIO_SHIM_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct ksl_ma_engine ksl_ma_engine;
typedef struct ksl_ma_sound ksl_ma_sound;
typedef struct ksl_ma_stream ksl_ma_stream;

ksl_ma_engine* ksl_ma_engine_create(uint32_t sample_rate, uint32_t channels,
                                    uint32_t period_frames, int* result);
void ksl_ma_engine_destroy(ksl_ma_engine* engine);
int ksl_ma_engine_set_volume(ksl_ma_engine* engine, float volume);

ksl_ma_sound* ksl_ma_sound_load_file(ksl_ma_engine* engine, const char* path,
                                     int streaming, int* result);
void ksl_ma_sound_destroy(ksl_ma_sound* sound);
int ksl_ma_sound_play(ksl_ma_sound* sound);
int ksl_ma_sound_stop(ksl_ma_sound* sound);
int ksl_ma_sound_is_playing(ksl_ma_sound* sound);
int ksl_ma_sound_at_end(ksl_ma_sound* sound);
int ksl_ma_sound_set_volume(ksl_ma_sound* sound, float volume);
int ksl_ma_sound_set_pan(ksl_ma_sound* sound, float pan);
int ksl_ma_sound_set_pitch(ksl_ma_sound* sound, float pitch);
int ksl_ma_sound_seek_seconds(ksl_ma_sound* sound, float seconds);
int ksl_ma_sound_length_seconds(ksl_ma_sound* sound, float* seconds);
int ksl_ma_sound_cursor_seconds(ksl_ma_sound* sound, float* seconds);

ksl_ma_stream* ksl_ma_stream_create(ksl_ma_engine* engine, uint32_t sample_rate,
                                    uint32_t channels, uint32_t capacity_frames,
                                    int* result);
void ksl_ma_stream_destroy(ksl_ma_stream* stream);
uint32_t ksl_ma_stream_free_frames(ksl_ma_stream* stream);
uint32_t ksl_ma_stream_capacity_frames(ksl_ma_stream* stream);
int ksl_ma_stream_write(ksl_ma_stream* stream, const float* samples,
                        uint32_t frames, uint32_t* written);
int ksl_ma_stream_play(ksl_ma_stream* stream);
int ksl_ma_stream_stop(ksl_ma_stream* stream);
int ksl_ma_stream_pause(ksl_ma_stream* stream);
int ksl_ma_stream_resume(ksl_ma_stream* stream);
int ksl_ma_stream_is_playing(ksl_ma_stream* stream);
int ksl_ma_stream_set_volume(ksl_ma_stream* stream, float volume);
int ksl_ma_stream_set_pan(ksl_ma_stream* stream, float pan);
int ksl_ma_stream_set_pitch(ksl_ma_stream* stream, float pitch);

const char* ksl_ma_result_description(int result);

#ifdef __cplusplus
}
#endif

#endif
