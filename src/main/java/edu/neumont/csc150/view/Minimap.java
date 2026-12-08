package edu.neumont.csc150.view;

import edu.neumont.csc150.model.misc.MinimapSnapshot;
import javafx.animation.AnimationTimer;
import javafx.geometry.Point2D;
import javafx.geometry.VPos;
import javafx.scene.canvas.Canvas;
import javafx.scene.canvas.GraphicsContext;
import javafx.scene.layout.Region;
import javafx.scene.paint.Color;
import javafx.scene.text.Font;
import javafx.scene.text.FontWeight;
import javafx.scene.text.TextAlignment;

import java.util.List;
import java.util.function.Supplier;

public final class Minimap extends Region {
    private static final double INSET = 12;
    private static final double MAP_TOP = 38;
    private static final Color BACKGROUND = Color.web("#111721");
    private static final Color MAP_BACKGROUND = Color.web("#202938");
    private static final Color WALL = Color.web("#a1b0c3");
    private static final Color TEXT = Color.web("#e2e9f4");
    private static final Color PLAYER = Color.web("#68e1ff");
    private static final Color MUFFIN = Color.web("#ffd470");
    private static final Color ENEMY = Color.web("#ff827e");
    private static final Font TITLE_FONT = Font.font("System", FontWeight.BOLD, 15);
    private static final Font LABEL_FONT = Font.font(12);

    private final Canvas canvas = new Canvas();
    private MinimapSnapshot snapshot;

    public Minimap(Supplier<MinimapSnapshot> currentSnapshot) {
        getChildren().add(canvas);
        setMouseTransparent(true);

        AnimationTimer timer = new AnimationTimer() {
            @Override
            public void handle(long now) {
                MinimapSnapshot next = currentSnapshot.get();
                if (next != snapshot) {
                    snapshot = next;
                    draw();
                }
            }
        };
        sceneProperty().addListener((observable, oldScene, newScene) -> {
            if (newScene == null) timer.stop();
            else timer.start();
        });
    }

    @Override
    protected void layoutChildren() {
        canvas.setWidth(getWidth());
        canvas.setHeight(getHeight());
        draw();
    }

    private void draw() {
        double width = canvas.getWidth();
        double height = canvas.getHeight();
        double mapHeight = height - MAP_TOP - 36;
        if (width <= 4 * INSET || mapHeight <= 2 * INSET) return;

        GraphicsContext graphics = canvas.getGraphicsContext2D();
        graphics.setFill(BACKGROUND);
        graphics.fillRect(0, 0, width, height);
        graphics.setFill(MAP_BACKGROUND);
        graphics.fillRoundRect(INSET, MAP_TOP, width - 2 * INSET, mapHeight, 8, 8);

        graphics.setFill(TEXT);
        graphics.setTextBaseline(VPos.CENTER);
        graphics.setTextAlign(TextAlignment.LEFT);
        graphics.setFont(TITLE_FONT);
        graphics.fillText(levelName(), INSET, 20);

        graphics.setFont(LABEL_FONT);
        if (snapshot == null) {
            graphics.setTextAlign(TextAlignment.CENTER);
            graphics.fillText("The map appears during play.", width / 2, MAP_TOP + mapHeight / 2);
            return;
        }

        Projection projection = Projection.fit(snapshot.level().walls(), width, mapHeight);
        drawLevel(graphics, projection);

        double legendY = height - 18;
        drawPlayer(graphics, 19, legendY, 180);
        drawMuffin(graphics, 94, legendY);
        drawEnemy(graphics, 178, legendY);
        graphics.setFill(TEXT);
        graphics.fillText("Player", 30, legendY);
        graphics.fillText("Muffin", 105, legendY);
        graphics.fillText("Enemy", 189, legendY);
    }

    private String levelName() {
        if (snapshot == null) return "Minimap";

        return switch (snapshot.level().scene()) {
            case FIRST_FLOOR -> "First Floor";
            case SECOND_FLOOR -> "Second Floor";
            case GALLERY -> "Gallery";
            case BOSS_ROOM -> "Boss Room";
            default -> "Minimap";
        };
    }

    private void drawLevel(GraphicsContext graphics, Projection projection) {
        graphics.setFill(WALL);
        for (List<Point2D> wall : snapshot.level().walls()) {
            double[] x = new double[wall.size()];
            double[] y = new double[wall.size()];
            for (int i = 0; i < wall.size(); i++) {
                x[i] = projection.x(wall.get(i));
                y[i] = projection.y(wall.get(i));
            }
            graphics.fillPolygon(x, y, wall.size());
        }

        for (MinimapSnapshot.Enemy enemy : snapshot.enemies()) {
            double x = projection.x(enemy.position());
            double y = projection.y(enemy.position());
            drawEnemy(graphics, x, y);
            if (enemy.hasMuffin()) drawMuffinRing(graphics, x, y);
        }
        for (Point2D muffin : snapshot.muffins()) {
            drawMuffin(graphics, projection.x(muffin), projection.y(muffin));
        }

        double playerX = projection.x(snapshot.player());
        double playerY = projection.y(snapshot.player());
        drawPlayer(graphics, playerX, playerY, snapshot.playerRotation());
        if (snapshot.playerHasMuffin()) drawMuffinRing(graphics, playerX, playerY);
    }

    private static void drawEnemy(GraphicsContext graphics, double x, double y) {
        graphics.setFill(ENEMY);
        graphics.fillOval(x - 3.5, y - 3.5, 7, 7);
    }

    private static void drawMuffin(GraphicsContext graphics, double x, double y) {
        graphics.setFill(MUFFIN);
        graphics.fillPolygon(new double[]{x, x + 5, x, x - 5}, new double[]{y - 5, y, y + 5, y}, 4);
    }

    private static void drawMuffinRing(GraphicsContext graphics, double x, double y) {
        graphics.setStroke(MUFFIN);
        graphics.setLineWidth(1.5);
        graphics.strokeOval(x - 8, y - 8, 16, 16);
    }

    private static void drawPlayer(GraphicsContext graphics, double x, double y, float rotation) {
        graphics.save();
        graphics.translate(x, y);
        graphics.rotate(180 - rotation);
        graphics.setFill(PLAYER);
        graphics.fillPolygon(new double[]{0, 5, 0, -5}, new double[]{-6, 5, 3, 5}, 4);
        graphics.restore();
    }

    // Point2D stores world X and Z. Positive Z goes up on the map.
    private record Projection(double scale, double offsetX, double offsetY) {
        static Projection fit(List<List<Point2D>> walls, double width, double mapHeight) {
            double minX = Double.POSITIVE_INFINITY;
            double maxX = Double.NEGATIVE_INFINITY;
            double minZ = Double.POSITIVE_INFINITY;
            double maxZ = Double.NEGATIVE_INFINITY;
            for (List<Point2D> wall : walls) {
                for (Point2D corner : wall) {
                    minX = Math.min(minX, corner.getX());
                    maxX = Math.max(maxX, corner.getX());
                    minZ = Math.min(minZ, corner.getY());
                    maxZ = Math.max(maxZ, corner.getY());
                }
            }

            double scale = Math.min((width - 4 * INSET) / (maxX - minX), (mapHeight - 2 * INSET) / (maxZ - minZ));
            return new Projection(scale, width / 2 - (minX + maxX) / 2 * scale,
                    MAP_TOP + mapHeight / 2 + (minZ + maxZ) / 2 * scale);
        }

        double x(Point2D position) {
            return offsetX + position.getX() * scale;
        }

        double y(Point2D position) {
            return offsetY - position.getY() * scale;
        }
    }
}
