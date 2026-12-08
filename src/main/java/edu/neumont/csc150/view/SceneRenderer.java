package edu.neumont.csc150.view;

import edu.neumont.csc150.model.colliders.HitBox;
import edu.neumont.csc150.model.misc.Camera;
import edu.neumont.csc150.model.misc.Color;
import edu.neumont.csc150.model.misc.raycast.HitInfo;
import edu.neumont.csc150.model.misc.raycast.Raycast;
import edu.neumont.csc150.service.CollisionService;
import edu.neumont.csc150.service.ColorService;
import edu.neumont.csc150.service.ConfigService;
import edu.neumont.csc150.service.Injectable;
import org.jline.terminal.Terminal;
import org.jline.terminal.TerminalBuilder;

import java.io.IOException;
import java.io.Writer;
import java.util.Arrays;

public class SceneRenderer extends UITask {
    private final Terminal terminal;
    private final Writer writer;

    private final CollisionService collisionService;
    private final ConfigService configService;

    public SceneRenderer(int screenWidth, int screenHeight, Injectable color, Injectable collision, Injectable config) {
        super(color);

        try {
            terminal = TerminalBuilder.builder().system(true).build();
            writer = terminal.writer();
        } catch (IOException e) {
            throw new RuntimeException(e);
        }

        frameBuffer = new long[screenHeight][screenWidth];
        collisionService = (CollisionService) collision;
        configService = (ConfigService) config;
    }

    public void drawWorld(Camera camera) {
        HitBox[] hitBoxes = collisionService.snapshotHitBoxes();
        Raycast[][] rays = camera.rays;
        for (int row = 0; row < frameBuffer.length; row++) {
            for (int column = 0; column < frameBuffer[row].length; column++) {
                HitInfo<HitBox> hit = collisionService.raycastHit(hitBoxes, rays[row][column]);
                if (hit == null) continue;

                byte brightness = colorService.getBrightnessFromDistance(hit.getDistance(), configService.brightness);
                frameBuffer[row][column] = colorService.getColoredBrightness(hit.getColor(), brightness);
            }
        }
    }

    public void clearBackground(Color color, byte brightness) {
        long pixel = colorService.getColoredBrightness(color, brightness);
        for (long[] row : frameBuffer)
            Arrays.fill(row, pixel);
    }

    public void endDrawing() {
        StringBuilder sb = new StringBuilder(frameBuffer.length * frameBuffer[0].length * 3);
        long previousColor = -1;

        for (int x = 0; x < frameBuffer.length; x++) {
            for (int y = 0; y < frameBuffer[x].length; y++) {
                char character = colorService.getUncoloredCharacter(frameBuffer[x][y]);

                if (ColorService.FULL_ANSI_COLOR_SUPPORT) {
                    long color = colorService.getANSIColor(frameBuffer[x][y]);
                    if (previousColor != color) {
                        sb.append(colorService.getANSIColorString(color));
                        previousColor = color;
                    }
                } else {
                    Color color = colorService.getColor(frameBuffer[x][y]);
                    if (previousColor != color.toLong()) {
                        sb.append(colorService.getRawColorCode(color.getConsoleColor()));
                        previousColor = color.toLong();
                    }
                }

                sb.append(character);

                if (y == frameBuffer[x].length - 1)
                    sb.append('\n');
            }
        }

        try {
            writer.write("\033[H");
            writer.write(sb.toString());
            writer.flush();
        } catch (IOException e) {
            throw new RuntimeException(e);
        }
    }

    public void close() {
        try {
            terminal.close();
            writer.close();
        } catch (IOException e) {
            throw new RuntimeException(e);
        }
    }
}
