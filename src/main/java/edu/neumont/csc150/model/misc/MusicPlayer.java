package edu.neumont.csc150.model.misc;

import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;
import javax.sound.sampled.LineUnavailableException;
import javax.sound.sampled.SourceDataLine;
import javax.sound.sampled.UnsupportedAudioFileException;
import java.io.File;
import java.io.IOException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MusicPlayer implements AutoCloseable {
    private record Track(File file, boolean loop) {}

    private final ExecutorService playback = Executors.newSingleThreadExecutor(
            Thread.ofPlatform().name("Scene music").daemon().factory()
    );
    private volatile Track currentTrack;

    public synchronized void play(String file, boolean loop) {
        Track track = new Track(new File(file), loop);
        currentTrack = track;
        playback.execute(() -> play(track));
    }

    public void stop() {
        currentTrack = null;
    }

    private void play(Track track) {
        if (currentTrack != track) return;

        try (AudioInputStream encoded = AudioSystem.getAudioInputStream(track.file());
             AudioInputStream input = AudioPlayer.decode(encoded)) {
            AudioFormat format = input.getFormat();
            byte[] samples = input.readAllBytes();
            if (samples.length == 0 || currentTrack != track) return;

            // Keep writes and line shutdown on the same thread. Stopping a Clip from a
            // scene callback can block while Java Sound is writing to the device.
            try (SourceDataLine line = AudioSystem.getSourceDataLine(format)) {
                line.open(format);
                line.start();
                int chunkSize = 1024 * format.getFrameSize();

                do {
                    for (int offset = 0; offset < samples.length && currentTrack == track; offset += chunkSize) {
                        int length = Math.min(chunkSize, samples.length - offset);
                        line.write(samples, offset, length);
                    }
                } while (track.loop() && currentTrack == track);

                if (currentTrack == track) line.drain();
                else line.flush();
            }
        } catch (IOException | UnsupportedAudioFileException | LineUnavailableException | IllegalArgumentException e) {
            System.err.println("Could not play scene music " + track.file() + " (" + e.getMessage() + ")");
        }
    }

    @Override
    public synchronized void close() {
        stop();
        playback.shutdownNow();
    }
}
