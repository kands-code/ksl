#include "shim.h"

#define STB_VORBIS_HEADER_ONLY
#include "stb_vorbis.c"

#define MINIAUDIO_IMPLEMENTATION
#include "miniaudio.h"

#undef STB_VORBIS_HEADER_ONLY
#include "stb_vorbis.c"

#include <stdlib.h>
#include <string.h>

struct ksl_ma_engine {
  ma_engine engine;
};

struct ksl_ma_sound {
  ma_sound sound;
};

struct ksl_ma_stream {
  ma_data_source_base base;
  ma_pcm_rb rb;
  ma_sound sound;
  ma_mutex lock;
  ma_uint32 channels;
  ma_uint32 capacity;
};

static ma_result stream_read(ma_data_source *data_source, void *frames_out,
                             ma_uint64 frame_count, ma_uint64 *frames_read);
static ma_result stream_seek(ma_data_source *data_source,
                             ma_uint64 frame_index);
static ma_result stream_data_format(ma_data_source *data_source,
                                    ma_format *format, ma_uint32 *channels,
                                    ma_uint32 *sample_rate,
                                    ma_channel *channel_map,
                                    size_t channel_map_cap);
static ma_result stream_cursor(ma_data_source *data_source, ma_uint64 *cursor);
static ma_result stream_length(ma_data_source *data_source, ma_uint64 *length);

static ma_data_source_vtable g_stream_vtable = {
    stream_read, stream_seek, stream_data_format, stream_cursor, stream_length,
    NULL,        0,
};

ksl_ma_engine *ksl_ma_engine_create(uint32_t sample_rate, uint32_t channels,
                                    uint32_t period_frames, int *result) {
  if (result == NULL) {
    return NULL;
  }
  *result = MA_SUCCESS;

  ksl_ma_engine *engine = (ksl_ma_engine *)calloc(1, sizeof(*engine));
  if (engine == NULL) {
    *result = MA_OUT_OF_MEMORY;
    return NULL;
  }

  ma_engine_config config = ma_engine_config_init();
  config.sampleRate = sample_rate;
  config.channels = channels;
  config.periodSizeInFrames = period_frames;

  ma_result r = ma_engine_init(&config, &engine->engine);
  if (r != MA_SUCCESS) {
    free(engine);
    *result = (int)r;
    return NULL;
  }
  return engine;
}

void ksl_ma_engine_destroy(ksl_ma_engine *engine) {
  if (engine == NULL) {
    return;
  }
  ma_engine_uninit(&engine->engine);
  free(engine);
}

int ksl_ma_engine_set_volume(ksl_ma_engine *engine, float volume) {
  if (engine == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_engine_set_volume(&engine->engine, volume);
}

ksl_ma_sound *ksl_ma_sound_load_file(ksl_ma_engine *engine, const char *path,
                                     int streaming, int *result) {
  if (result == NULL) {
    return NULL;
  }
  *result = MA_SUCCESS;
  if (engine == NULL || path == NULL) {
    *result = MA_INVALID_ARGS;
    return NULL;
  }

  ksl_ma_sound *sound = (ksl_ma_sound *)calloc(1, sizeof(*sound));
  if (sound == NULL) {
    *result = MA_OUT_OF_MEMORY;
    return NULL;
  }

  ma_uint32 flags = MA_SOUND_FLAG_NO_SPATIALIZATION;
  flags |= streaming ? MA_SOUND_FLAG_STREAM : MA_SOUND_FLAG_DECODE;

  ma_result r = ma_sound_init_from_file(&engine->engine, path, flags, NULL,
                                        NULL, &sound->sound);
  if (r != MA_SUCCESS) {
    free(sound);
    *result = (int)r;
    return NULL;
  }
  return sound;
}

void ksl_ma_sound_destroy(ksl_ma_sound *sound) {
  if (sound == NULL) {
    return;
  }
  ma_sound_uninit(&sound->sound);
  free(sound);
}

int ksl_ma_sound_play(ksl_ma_sound *sound) {
  if (sound == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_start(&sound->sound);
}

int ksl_ma_sound_stop(ksl_ma_sound *sound) {
  if (sound == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_stop(&sound->sound);
}

int ksl_ma_sound_is_playing(ksl_ma_sound *sound) {
  if (sound == NULL) {
    return 0;
  }
  return ma_sound_is_playing(&sound->sound) ? 1 : 0;
}

int ksl_ma_sound_at_end(ksl_ma_sound *sound) {
  if (sound == NULL) {
    return 0;
  }
  return ma_sound_at_end(&sound->sound) ? 1 : 0;
}

int ksl_ma_sound_set_volume(ksl_ma_sound *sound, float volume) {
  if (sound == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_sound_set_volume(&sound->sound, volume);
  return MA_SUCCESS;
}

int ksl_ma_sound_set_pan(ksl_ma_sound *sound, float pan) {
  if (sound == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_sound_set_pan(&sound->sound, pan);
  return MA_SUCCESS;
}

int ksl_ma_sound_set_pitch(ksl_ma_sound *sound, float pitch) {
  if (sound == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_sound_set_pitch(&sound->sound, pitch);
  return MA_SUCCESS;
}

int ksl_ma_sound_seek_seconds(ksl_ma_sound *sound, float seconds) {
  if (sound == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_seek_to_second(&sound->sound, seconds);
}

int ksl_ma_sound_length_seconds(ksl_ma_sound *sound, float *seconds) {
  if (sound == NULL || seconds == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_get_length_in_seconds(&sound->sound, seconds);
}

int ksl_ma_sound_cursor_seconds(ksl_ma_sound *sound, float *seconds) {
  if (sound == NULL || seconds == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_get_cursor_in_seconds(&sound->sound, seconds);
}

ksl_ma_stream *ksl_ma_stream_create(ksl_ma_engine *engine, uint32_t sample_rate,
                                    uint32_t channels, uint32_t capacity_frames,
                                    int *result) {
  if (result == NULL) {
    return NULL;
  }
  *result = MA_SUCCESS;
  if (engine == NULL || sample_rate == 0 || channels == 0 ||
      capacity_frames == 0) {
    *result = MA_INVALID_ARGS;
    return NULL;
  }

  ksl_ma_stream *stream = (ksl_ma_stream *)calloc(1, sizeof(*stream));
  if (stream == NULL) {
    *result = MA_OUT_OF_MEMORY;
    return NULL;
  }
  stream->channels = channels;
  stream->capacity = capacity_frames;

  ma_result r = ma_mutex_init(&stream->lock);
  if (r != MA_SUCCESS) {
    free(stream);
    *result = (int)r;
    return NULL;
  }

  r = ma_pcm_rb_init(ma_format_f32, channels, capacity_frames, NULL, NULL,
                     &stream->rb);
  if (r != MA_SUCCESS) {
    ma_mutex_uninit(&stream->lock);
    free(stream);
    *result = (int)r;
    return NULL;
  }
  ma_pcm_rb_set_sample_rate(&stream->rb, sample_rate);

  ma_data_source_config config = ma_data_source_config_init();
  config.vtable = &g_stream_vtable;
  r = ma_data_source_init(&config, &stream->base);
  if (r != MA_SUCCESS) {
    ma_pcm_rb_uninit(&stream->rb);
    ma_mutex_uninit(&stream->lock);
    free(stream);
    *result = (int)r;
    return NULL;
  }

  r = ma_sound_init_from_data_source(&engine->engine, &stream->base,
                                     MA_SOUND_FLAG_NO_SPATIALIZATION, NULL,
                                     &stream->sound);
  if (r != MA_SUCCESS) {
    ma_data_source_uninit(&stream->base);
    ma_pcm_rb_uninit(&stream->rb);
    ma_mutex_uninit(&stream->lock);
    free(stream);
    *result = (int)r;
    return NULL;
  }
  return stream;
}

void ksl_ma_stream_destroy(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return;
  }
  ma_sound_uninit(&stream->sound);
  ma_data_source_uninit(&stream->base);
  ma_pcm_rb_uninit(&stream->rb);
  ma_mutex_uninit(&stream->lock);
  free(stream);
}

uint32_t ksl_ma_stream_free_frames(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return 0;
  }
  ma_mutex_lock(&stream->lock);
  ma_uint32 free_frames = ma_pcm_rb_available_write(&stream->rb);
  ma_mutex_unlock(&stream->lock);
  return free_frames;
}

uint32_t ksl_ma_stream_capacity_frames(ksl_ma_stream *stream) {
  return stream == NULL ? 0 : stream->capacity;
}

int ksl_ma_stream_write(ksl_ma_stream *stream, const float *samples,
                        uint32_t frames, uint32_t *written) {
  if (written == NULL) {
    return MA_INVALID_ARGS;
  }
  *written = 0;
  if (stream == NULL || (samples == NULL && frames > 0)) {
    return MA_INVALID_ARGS;
  }

  ma_mutex_lock(&stream->lock);
  ma_uint32 total = 0;
  while (total < frames) {
    ma_uint32 chunk = frames - total;
    void *dst = NULL;
    ma_result r = ma_pcm_rb_acquire_write(&stream->rb, &chunk, &dst);
    if (r != MA_SUCCESS || chunk == 0) {
      ma_mutex_unlock(&stream->lock);
      *written = total;
      return r == MA_SUCCESS ? MA_SUCCESS : (int)r;
    }
    memcpy(dst, samples + (size_t)total * stream->channels,
           (size_t)chunk * stream->channels * sizeof(float));
    ma_pcm_rb_commit_write(&stream->rb, chunk);
    total += chunk;
  }
  ma_mutex_unlock(&stream->lock);
  *written = total;
  return MA_SUCCESS;
}

int ksl_ma_stream_play(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_start(&stream->sound);
}

int ksl_ma_stream_stop(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_result r = ma_sound_stop(&stream->sound);
  ma_mutex_lock(&stream->lock);
  ma_pcm_rb_reset(&stream->rb);
  ma_mutex_unlock(&stream->lock);
  return (int)r;
}

int ksl_ma_stream_pause(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_stop(&stream->sound);
}

int ksl_ma_stream_resume(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  return (int)ma_sound_start(&stream->sound);
}

int ksl_ma_stream_is_playing(ksl_ma_stream *stream) {
  if (stream == NULL) {
    return 0;
  }
  return ma_sound_is_playing(&stream->sound) ? 1 : 0;
}

int ksl_ma_stream_set_volume(ksl_ma_stream *stream, float volume) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_sound_set_volume(&stream->sound, volume);
  return MA_SUCCESS;
}

int ksl_ma_stream_set_pan(ksl_ma_stream *stream, float pan) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_sound_set_pan(&stream->sound, pan);
  return MA_SUCCESS;
}

int ksl_ma_stream_set_pitch(ksl_ma_stream *stream, float pitch) {
  if (stream == NULL) {
    return MA_INVALID_ARGS;
  }
  ma_sound_set_pitch(&stream->sound, pitch);
  return MA_SUCCESS;
}

const char *ksl_ma_result_description(int result) {
  return ma_result_description((ma_result)result);
}

static ma_result stream_read(ma_data_source *data_source, void *frames_out,
                             ma_uint64 frame_count, ma_uint64 *frames_read) {
  ksl_ma_stream *stream = (ksl_ma_stream *)data_source;
  float *out = (float *)frames_out;
  ma_uint64 remaining = frame_count;

  ma_mutex_lock(&stream->lock);
  while (remaining > 0) {
    ma_uint32 chunk =
        remaining > UINT32_MAX ? UINT32_MAX : (ma_uint32)remaining;
    void *src = NULL;
    ma_result r = ma_pcm_rb_acquire_read(&stream->rb, &chunk, &src);
    if (r != MA_SUCCESS || chunk == 0) {
      break;
    }
    memcpy(out, src, (size_t)chunk * stream->channels * sizeof(float));
    ma_pcm_rb_commit_read(&stream->rb, chunk);
    out += (size_t)chunk * stream->channels;
    remaining -= chunk;
  }
  ma_mutex_unlock(&stream->lock);

  if (remaining > 0) {
    memset(out, 0, (size_t)remaining * stream->channels * sizeof(float));
  }
  if (frames_read != NULL) {
    *frames_read = frame_count;
  }
  return MA_SUCCESS;
}

static ma_result stream_seek(ma_data_source *data_source,
                             ma_uint64 frame_index) {
  (void)data_source;
  (void)frame_index;
  return MA_NOT_IMPLEMENTED;
}

static ma_result stream_data_format(ma_data_source *data_source,
                                    ma_format *format, ma_uint32 *channels,
                                    ma_uint32 *sample_rate,
                                    ma_channel *channel_map,
                                    size_t channel_map_cap) {
  ksl_ma_stream *stream = (ksl_ma_stream *)data_source;
  if (format != NULL) {
    *format = ma_pcm_rb_get_format(&stream->rb);
  }
  if (channels != NULL) {
    *channels = stream->channels;
  }
  if (sample_rate != NULL) {
    *sample_rate = ma_pcm_rb_get_sample_rate(&stream->rb);
  }
  if (channel_map != NULL && channel_map_cap > 0) {
    ma_channel_map_init_standard(ma_standard_channel_map_default, channel_map,
                                 channel_map_cap, stream->channels);
  }
  return MA_SUCCESS;
}

static ma_result stream_cursor(ma_data_source *data_source, ma_uint64 *cursor) {
  (void)data_source;
  if (cursor != NULL) {
    *cursor = 0;
  }
  return MA_NOT_IMPLEMENTED;
}

static ma_result stream_length(ma_data_source *data_source, ma_uint64 *length) {
  (void)data_source;
  if (length != NULL) {
    *length = 0;
  }
  return MA_NOT_IMPLEMENTED;
}
