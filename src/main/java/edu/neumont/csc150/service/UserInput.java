package edu.neumont.csc150.service;

import edu.neumont.csc150.model.misc.Vector3;
import javafx.animation.AnimationTimer;
import javafx.application.Platform;
import javafx.beans.value.ChangeListener;
import javafx.geometry.Point2D;
import javafx.scene.Cursor;
import javafx.scene.Scene;
import javafx.scene.input.KeyCode;
import javafx.scene.input.MouseEvent;
import javafx.scene.robot.Robot;
import javafx.stage.Window;

import java.util.HashSet;
import java.util.Set;

public class UserInput implements Injectable {
    private volatile KeyCode keyPressed;
    private final Set<KeyCode> keyDown = new HashSet<>();
    private volatile KeyCode keyUp;

    private volatile MouseEvent leftMouse;
    private volatile MouseEvent middleMouse;
    private volatile MouseEvent rightMouse;
    private Vector3 mouseMovement = Vector3.zero();
    private boolean lockMouse;
    private boolean mouseCaptureActive;
    private Point2D lastMousePosition;
    private Robot robot;
    private Cursor previousCursor;

    private final Scene scene;
    private final boolean waylandSession = "Linux".equalsIgnoreCase(System.getProperty("os.name"))
            && ("wayland".equalsIgnoreCase(System.getenv("XDG_SESSION_TYPE"))
                    || !System.getenv().getOrDefault("WAYLAND_DISPLAY", "").isBlank());
    private final ChangeListener<Boolean> focusListener = (observable, wasFocused, focused) -> updateMouseLock();
    private final AnimationTimer mouseTimer = new AnimationTimer() {
        @Override
        public void handle(long now) {
            sampleMouseMovement();
        }
    };

    public UserInput(Scene scene) {
        this.scene = scene;
    }

    @Override
    public void startService() {
        robot = new Robot();
        startKeyboardService();
        startMouseService();
        scene.getWindow().focusedProperty().addListener(focusListener);
        updateMouseLock();
    }

    @Override
    public void stopService() {
        if (!Platform.isFxApplicationThread()) {
            Platform.runLater(this::stopService);
            return;
        }

        scene.getWindow().focusedProperty().removeListener(focusListener);
        setMouseLocked(false);
    }

    private void startMouseService() {
        scene.setOnMousePressed((event) -> {
            switch (event.getButton()) {
                case PRIMARY -> leftMouse = event;
                case MIDDLE -> middleMouse = event;
                case SECONDARY -> rightMouse = event;
            }
        });

        scene.setOnMouseReleased((event) -> {
            switch (event.getButton()) {
                case PRIMARY -> leftMouse = event;
                case MIDDLE -> middleMouse = event;
                case SECONDARY -> rightMouse = event;
            }
        });
    }

    public void setMouseLocked(boolean locked) {
        lockMouse = locked;
        updateMouseLock();
    }

    private void updateMouseLock() {
        boolean captureMouse = lockMouse && scene.getWindow().isFocused();
        if (captureMouse == mouseCaptureActive) return;
        mouseCaptureActive = captureMouse;

        if (captureMouse) {
            if (waylandSession) {
                previousCursor = scene.getCursor();
                // XWayland can lock the pointer to the focused surface when a hidden cursor is warped.
                scene.setCursor(Cursor.NONE);
            }
            mouseTimer.start();
        } else {
            mouseTimer.stop();
            if (waylandSession) {
                scene.setCursor(previousCursor);
            }
            lastMousePosition = null;
            synchronized (this) {
                mouseMovement = Vector3.zero();
                leftMouse = null;
                middleMouse = null;
                rightMouse = null;
            }
        }
    }

    private void sampleMouseMovement() {
        Window window = scene.getWindow();
        double left = window.getX() + scene.getX();
        double top = window.getY() + scene.getY();
        double width = scene.getWidth();
        double height = scene.getHeight();
        Point2D pointer = robot.getMousePosition();
        if (pointer.getX() < left || pointer.getX() >= left + width
                || pointer.getY() < top || pointer.getY() >= top + height) {
            lastMousePosition = null;
            return;
        }

        if (lastMousePosition != null) {
            Point2D movement = pointer.subtract(lastMousePosition);
            synchronized (this) {
                mouseMovement.x += (float) movement.getX();
                mouseMovement.y += (float) movement.getY();
            }
        }

        Point2D center = new Point2D(Math.round(left + width / 2), Math.round(top + height / 2));
        if (lastMousePosition == null || !pointer.equals(center)) {
            robot.mouseMove(center);
            // If the compositor declines the warp, keep measuring from the real position.
            pointer = robot.getMousePosition();
        }
        lastMousePosition = pointer;
    }

    public synchronized MouseEvent getLeftMouse() {
        return leftMouse;
    }

    public synchronized MouseEvent getMiddleMouse() {
        return middleMouse;
    }

    public synchronized MouseEvent getRightMouse() {
        return rightMouse;
    }

    public synchronized Vector3 getMouseMovement() {
        Vector3 movement = mouseMovement;
        mouseMovement = Vector3.zero();
        return movement;
    }

    private synchronized void startKeyboardService() {
        scene.setOnKeyPressed((event) -> {
            keyPressed = event.getCode();
            keyDown.add(keyPressed);
        });

        scene.setOnKeyReleased((event) -> {
            keyUp = event.getCode();
            keyDown.remove(keyUp);
        });
    }

    public synchronized char getKeyPressed() {
        if (keyPressed == null)
            return KeyCode.CLEAR.getChar().charAt(0);

        char key = keyPressed.getChar().charAt(0);

        keyPressed = null;

        return key;
    }

    public synchronized Set<KeyCode> getKeyDown() {
        return new HashSet<>(keyDown);
    }

    public synchronized char getKeyUp() {
        if (keyUp == null)
            return KeyCode.CLEAR.getChar().charAt(0);

        char key = keyUp.getChar().charAt(0);

        keyUp = null;

        return key;
    }
}
