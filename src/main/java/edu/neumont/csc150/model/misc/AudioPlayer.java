package edu.neumont.csc150.model.misc;

import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;
import javax.sound.sampled.Clip;
import javax.sound.sampled.FloatControl;
import java.io.File;

public class AudioPlayer {
    private final Clip clip;

    public AudioPlayer(String filePath) {
        try (AudioInputStream encoded = AudioSystem.getAudioInputStream(new File(filePath));
             AudioInputStream decoded = decode(encoded)) {
            clip = AudioSystem.getClip();
            try {
                clip.open(decoded);
            } catch (Exception e) {
                clip.close();
                throw e;
            }
        } catch (Exception e) {
            throw new RuntimeException("Could not open audio file " + filePath, e);
        }
    }

    static AudioInputStream decode(AudioInputStream encoded) {
        AudioFormat format = encoded.getFormat();
        AudioFormat pcm = new AudioFormat(format.getSampleRate(), 16, format.getChannels(), true, false);
        return AudioSystem.getAudioInputStream(pcm, encoded);
    }

    public void play() {
        clip.setFramePosition(0);
        clip.start();
    }

    public void pause() {
        clip.stop();
    }

    public void loop() {
        clip.loop(Clip.LOOP_CONTINUOUSLY);
    }

    public void stop() {
        pause();
        clip.close();
    }

    public void setVolume(float volume) {
        volume = Math.min(Math.max(0, volume), 1);
        FloatControl gainControl = (FloatControl) clip.getControl(FloatControl.Type.MASTER_GAIN);
        gainControl.setValue(20 * (float) Math.log10(volume));
    }
}
