package edu.neumont.csc150.model.misc;

import edu.neumont.csc150.model.enums.SceneType;
import javafx.geometry.Point2D;

import java.util.List;

public record MinimapSnapshot(Level level, Point2D player, float playerRotation, boolean playerHasMuffin,
                              List<Enemy> enemies, List<Point2D> muffins) {
    public record Level(SceneType scene, List<List<Point2D>> walls) {}

    public record Enemy(Point2D position, boolean hasMuffin) {}
}
