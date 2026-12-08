package edu.neumont.csc150.controller;

import edu.neumont.csc150.model.Muffin;
import edu.neumont.csc150.model.Player;
import edu.neumont.csc150.model.SirHoly;
import edu.neumont.csc150.model.colliders.HitBox;
import edu.neumont.csc150.model.enums.SceneType;
import edu.neumont.csc150.model.goblins.Goblin;
import edu.neumont.csc150.model.misc.AudioPlayer;
import edu.neumont.csc150.model.misc.Camera;
import edu.neumont.csc150.model.misc.MinimapSnapshot;
import edu.neumont.csc150.model.misc.SceneWrapper;
import edu.neumont.csc150.model.misc.Vector3;
import edu.neumont.csc150.model.projectiles.ProjectileManager;
import edu.neumont.csc150.service.*;
import javafx.geometry.Point2D;
import javafx.scene.input.KeyCode;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public final class GameController implements OnSceneChange {
    private final UserInput inputService;
    private final ConfigService configService;
    private final CollisionService collisionService;
    private final ProjectileManager projectileManager;
    private final SceneService sceneService;
    private final SoundService soundService;
    private volatile static Player player;
    public volatile static Camera camera;
    private final SceneWrapper sceneWrapper = new SceneWrapper();
    private final AudioPlayer reviveSound;
    private MinimapSnapshot.Level minimapLevel;
    private volatile MinimapSnapshot minimapSnapshot;

    public GameController(
            Injectable userInput,
            Injectable config,
            Injectable collision,
            Injectable scene,
            Injectable sound
    ) {
        inputService = (UserInput) userInput;
        configService = (ConfigService) config;
        collisionService = (CollisionService) collision;
        projectileManager = new ProjectileManager(collision, config);
        sceneService = (SceneService) scene;
        soundService = (SoundService) sound;

        sceneService.addOnSceneChange(this);
        inputService.setMouseLocked(true);
        reviveSound = soundService.create(
                "assets/audio/sound effects/Revive.ogg",
                false
        );
    }

    public void start() {
        soundService.stopMusic();

        switch (sceneWrapper.scene) {
            case TITLE, INTERMISSION, FIREBALL_CUTSCENE -> {
            }
            case INTRO_CUTSCENE -> startIntroCutscene();
            case FIRST_FLOOR, SECOND_FLOOR, GALLERY, BOSS_ROOM -> startGame(sceneWrapper.scene);
            case GAME_OVER -> startGameOver();
            default -> throw new IllegalStateException("Unexpected value: " + sceneWrapper.scene);
        }
    }

    public void initializeLoop() {
        Thread gameLoop = new Thread(() -> {
            while (!inputService.getKeyDown().contains(KeyCode.ESCAPE)) {
                synchronized (this) {
                    update(sceneWrapper);
                    if (minimapLevel != null) updateMinimap();

                    try {
                        this.wait(1000 / configService.framesPerSecond);
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                        throw new RuntimeException(e);
                    }
                }
            }

            InitController.exit();
        });

        gameLoop.start();
    }

    private void update(SceneWrapper wrapper) {
        switch (wrapper.scene) {
            case TITLE -> updateTitleScreen();
            case INTRO_CUTSCENE -> updateIntroCutscene();
            case FIRST_FLOOR, SECOND_FLOOR, GALLERY, BOSS_ROOM -> updateGame();
            case GAME_OVER -> updateGameOver();
            case INTERMISSION -> updateIntermission();
            case FIREBALL_CUTSCENE -> {
            }
            default -> throw new IllegalStateException("Unexpected value: " + sceneWrapper.scene);
        }
    }

    // region Title Screen
    private void updateTitleScreen() {
        if (inputService.getKeyPressed() == KeyCode.ENTER.getChar().charAt(0))
            sceneService.changeScene(SceneType.INTRO_CUTSCENE);
    }
    // endregion

    // region Intro Cutscene
    private void startIntroCutscene() {
        soundService.playMusic("assets/audio/I Cast Fireball Intro.ogg", false);
    }

    private void updateIntroCutscene() {
        if (inputService.getKeyPressed() == KeyCode.ENTER.getChar().charAt(0))
            sceneService.changeScene(SceneType.INTERMISSION);
    }
    // endregion

    // region Game
    private void startGame(SceneType scene) {
        if (player == null) {
            camera = new Camera(configService);
            player = new Player(inputService, configService, collisionService, camera, sceneService, soundService);
        }
        player.setPosition(Vector3.zero());
        player.rotation = 180;

        switch (scene) {
            case FIRST_FLOOR, SECOND_FLOOR -> soundService.playMusic("assets/audio/The Tower.ogg", true);
            case BOSS_ROOM -> soundService.playMusic("assets/audio/A Knoble Knight.ogg", true);
        }

        Map.loadLevel(scene);
        List<List<Point2D>> walls = Map.getLevelWalls().stream()
                .map(wall -> Arrays.stream(wall.getBoxCollider().getBottomFace())
                        .map(GameController::mapPoint)
                        .toList())
                .toList();
        minimapLevel = new MinimapSnapshot.Level(scene, walls);
        updateMinimap();
    }

    private void updateGame() {
        if (player == null) return;

        player.update();
        for (Goblin goblin : Map.getGoblins()) {
            if (player == null) break;
            goblin.update(player.getPosition());
        }

        for (Muffin muffin : Map.getMuffins()) {
            if (player == null) break;
            muffin.update(player.getPosition());
        }

        for (HitBox trigger : Map.getTriggerColliders())
            trigger.getCollision(player.getCollider());

        if (Map.getSirHoly() != null)
            Map.getSirHoly().update(player.getPosition());

        projectileManager.update();

        configService.updateDeltaTime();
    }

    public static Player getPlayer() {
        return player;
    }

    public MinimapSnapshot getMinimapSnapshot() {
        return minimapSnapshot;
    }

    private void updateMinimap() {
        List<MinimapSnapshot.Enemy> enemies = new ArrayList<>();
        for (Goblin goblin : Map.getGoblins()) {
            enemies.add(new MinimapSnapshot.Enemy(mapPoint(goblin.getPosition()), goblin.hasMuffin));
        }
        SirHoly boss = Map.getSirHoly();
        if (boss != null) {
            enemies.add(new MinimapSnapshot.Enemy(mapPoint(boss.getPosition()), false));
        }

        List<Point2D> muffins = Map.getMuffins().stream()
                .map(muffin -> mapPoint(muffin.getPosition()))
                .toList();
        minimapSnapshot = new MinimapSnapshot(minimapLevel, mapPoint(player.getPosition()), player.rotation,
                player.isHoldingMuffin(), List.copyOf(enemies), muffins);
    }

    private static Point2D mapPoint(Vector3 position) {
        return new Point2D(position.x, position.z);
    }
    // endregion

    // region Game Over
    private void startGameOver() {
        soundService.playMusic("assets/audio/Game Over.ogg", true);
        player = null;
        camera = null;
    }

    private void updateGameOver() {
        if (inputService.getKeyPressed() == KeyCode.ENTER.getChar().charAt(0))
            new Thread(() -> {
                synchronized (this) {
                    soundService.stopMusic();
                    reviveSound.play();

                    try {
                        this.wait(2000);
                    } catch (InterruptedException e) {
                        throw new RuntimeException(e);
                    }

                    sceneService.changeScene(SceneType.FIRST_FLOOR);
                }
            }).start();
    }
    //endregion

    // region Intermission
    private void updateIntermission() {
        if (inputService.getKeyPressed() == KeyCode.ENTER.getChar().charAt(0)) {
            SceneType changeTo = switch (sceneService.getPreviousScene()) {
                case INTRO_CUTSCENE -> SceneType.FIRST_FLOOR;
                case FIRST_FLOOR -> SceneType.SECOND_FLOOR;
                case SECOND_FLOOR -> SceneType.GALLERY;
                case GALLERY -> SceneType.BOSS_ROOM;
                default -> throw new IllegalStateException("Unexpected value: " + sceneService.getPreviousScene());
            };

            sceneService.changeScene(changeTo);
        }
    }
    // endregion

    @Override
    public synchronized void sceneChangeEvent(SceneType scene) {
        minimapLevel = null;
        minimapSnapshot = null;
        sceneWrapper.scene = scene;
        Map.clearLevel();
        start();
    }
}
