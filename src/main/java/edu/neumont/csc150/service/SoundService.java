package edu.neumont.csc150.service;

import edu.neumont.csc150.model.misc.AudioPlayer;
import edu.neumont.csc150.model.misc.MusicPlayer;

import javax.sound.sampled.AudioSystem;
import javax.sound.sampled.Clip;
import javax.sound.sampled.Mixer;
import javax.sound.sampled.SourceDataLine;
import java.util.ArrayList;
import java.util.List;

public class SoundService implements Injectable {
    private List<AudioPlayer> players;
    private MusicPlayer music;

    @Override
    public void startService() {
        preferSystemOutput();
        players = new ArrayList<>();
        music = new MusicPlayer();
    }

    private void preferSystemOutput() {
        // Java Sound can pick a hardware loopback mixer ahead of the ALSA default output.
        for (Mixer.Info mixer : AudioSystem.getMixerInfo()) {
            if (!mixer.getName().equals("default [default]")) continue;

            String selection = "#" + mixer.getName();
            String clipProperty = Clip.class.getName();
            String sourceProperty = SourceDataLine.class.getName();
            if (System.getProperty(clipProperty) == null) System.setProperty(clipProperty, selection);
            if (System.getProperty(sourceProperty) == null) System.setProperty(sourceProperty, selection);
            return;
        }
    }

    @Override
    public void stopService() {
        music.close();
        players.forEach(AudioPlayer::stop);
        players = null;
    }

    public void playMusic(String file, boolean loop) {
        music.play(file, loop);
    }

    public void stopMusic() {
        music.stop();
    }

    public AudioPlayer create(String file, boolean loop) {
        AudioPlayer audioPlayer = new AudioPlayer(file);
        players.add(audioPlayer);
        if (loop) audioPlayer.loop();
        return audioPlayer;
    }

    public void stop(AudioPlayer audioPlayer) {
        audioPlayer.stop();
        players.remove(audioPlayer);
    }
}
