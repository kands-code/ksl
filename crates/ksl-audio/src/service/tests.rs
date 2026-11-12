//! 音频服务的设备生命周期, 资源状态与参数校验.

use ksl_catalog::audio::AudioError;

use super::AudioService;
use crate::backend::recording::RecordingAudioBackend;

#[test]
fn device_lifecycle_controls_resources() {
    let recorder = RecordingAudioBackend::new();
    let service = AudioService::with_backend(Box::new(recorder.clone()));
    assert!(matches!(
        service.load_sound("a.wav"),
        Err(AudioError::NotInitialized)
    ));
    service.init_device().expect("设备应可初始化");
    assert!(service.is_device_ready());
    assert!(matches!(
        service.init_device(),
        Err(AudioError::AlreadyInitialized)
    ));

    let sound = service.load_sound("a.wav").expect("声音应可加载");
    service.play_sound(sound).expect("声音应可播放");
    assert_eq!(service.is_sound_playing(sound), Ok(true));
    service.unload_sound(sound).expect("声音应可卸载");
    assert!(matches!(
        service.play_sound(sound),
        Err(AudioError::InvalidResource)
    ));

    service.close_device();
    assert!(!service.is_device_ready());
}

#[test]
fn stream_samples_must_match_channels() {
    let recorder = RecordingAudioBackend::new();
    let service = AudioService::with_backend(Box::new(recorder.clone()));
    service.init_device().expect("设备应可初始化");
    let stream = service.load_audio_stream(44_100, 2).expect("音频流应可创建");
    service
        .update_audio_stream(stream, &[0.0, 0.0, 1.0, 1.0])
        .expect("双声道样本应可写入");
    assert_eq!(recorder.stream_updates(), vec![(stream, 2)]);
    assert!(matches!(
        service.update_audio_stream(stream, &[0.0]),
        Err(AudioError::InvalidArgument(_))
    ));
}

#[test]
fn volume_and_pan_ranges_are_enforced() {
    let recorder = RecordingAudioBackend::new();
    let service = AudioService::with_backend(Box::new(recorder));
    service.init_device().expect("设备应可初始化");
    let sound = service.load_sound("a.wav").expect("声音应可加载");

    assert!(matches!(
        service.set_master_volume(1.1),
        Err(AudioError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.set_sound_volume(sound, -0.1),
        Err(AudioError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.set_sound_volume(sound, f32::NAN),
        Err(AudioError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.set_sound_pan(sound, 1.1),
        Err(AudioError::InvalidArgument(_))
    ));

    service.set_master_volume(0.0).expect("音量下界应可接受");
    service.set_master_volume(1.0).expect("音量上界应可接受");
    service.set_sound_pan(sound, -1.0).expect("声像下界应可接受");
    service.set_sound_pan(sound, 1.0).expect("声像上界应可接受");
}

#[test]
fn pitch_must_be_positive() {
    let recorder = RecordingAudioBackend::new();
    let service = AudioService::with_backend(Box::new(recorder));
    service.init_device().expect("设备应可初始化");
    let sound = service.load_sound("a.wav").expect("声音应可加载");
    assert!(matches!(
        service.set_sound_pitch(sound, 0.0),
        Err(AudioError::InvalidArgument(_))
    ));
}

#[test]
fn music_and_stream_parameters_are_validated() {
    let recorder = RecordingAudioBackend::new();
    let service = AudioService::with_backend(Box::new(recorder));
    service.init_device().expect("设备应可初始化");
    let music = service.load_music("a.ogg").expect("音乐应可加载");

    assert!(matches!(
        service.seek_music(music, -1.0),
        Err(AudioError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.set_stream_buffer_size_default(0),
        Err(AudioError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.load_audio_stream(0, 2),
        Err(AudioError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.load_audio_stream(44_100, 3),
        Err(AudioError::InvalidArgument(_))
    ));
}

#[test]
fn reopened_device_does_not_reuse_resource_ids() {
    let recorder = RecordingAudioBackend::new();
    let service = AudioService::with_backend(Box::new(recorder));
    service.init_device().expect("设备应可初始化");
    let first = service.load_sound("a.wav").expect("声音应可加载");
    service.close_device();
    service.init_device().expect("设备应可重新初始化");
    let second = service.load_sound("b.wav").expect("声音应可加载");
    assert_ne!(first, second);
}
