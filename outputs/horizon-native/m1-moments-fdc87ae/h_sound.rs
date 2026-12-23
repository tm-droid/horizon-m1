fn m1_moments_sound(
    sound: &crate::sound_engine::SoundPlayback<'_>,
    volume: &mut f32,
    pitch: &mut f32,
    cancel: &mut bool,
) {
    let heard = crate::m1_moments_sound::Heard {
        event: sound.identifier,
        source: sound.source,
        at: sound.position,
        relative: sound.relative,
        starting: sound.starting,
    };
    crate::m1_moments_sound::play(&heard, volume, pitch, cancel);
}
