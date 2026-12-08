package edu.neumont.csc150.controller;

import edu.neumont.csc150.model.enums.SceneType;
import edu.neumont.csc150.service.*;
import edu.neumont.csc150.view.Minimap;
import javafx.scene.Scene;
import javafx.scene.layout.StackPane;
import javafx.stage.Screen;
import javafx.stage.Stage;

public final class InitController {
    private static GameController gameController;
    private static RenderController renderController;

    private enum InjectableTypes {
        USER_INPUT,
        CONFIG,
        COLOR,
        COLLISION,
        SCENE,
        SOUND
    }

    private static Scene scene;

    private static Injectable[] injectables;

    private InitController() {
        throw new IllegalStateException("Utility class");
    }

    public static void init(Stage stage, boolean skipIntro) {
        stage.setTitle("Minimap (Focus for Controls)");
        stage.setMinWidth(270);
        stage.setMinHeight(175);
        StackPane root = new StackPane();
        scene = new Scene(root, 350, 230);
        stage.setX(Screen.getPrimary().getVisualBounds().getMaxX() - scene.getWidth());
        stage.setY(Screen.getPrimary().getVisualBounds().getMaxY() - scene.getHeight() - 50);
        stage.setScene(scene);
        stage.show();

        injectables = new Injectable[]{
                new UserInput(scene),
                new ConfigService(),
                new ColorService(),
                new CollisionService(),
                new SceneService(),
                new SoundService()
        };

        for (Injectable injectable : injectables)
            injectable.startService();

        gameController = new GameController(
                injectables[InjectableTypes.USER_INPUT.ordinal()],
                injectables[InjectableTypes.CONFIG.ordinal()],
                injectables[InjectableTypes.COLLISION.ordinal()],
                injectables[InjectableTypes.SCENE.ordinal()],
                injectables[InjectableTypes.SOUND.ordinal()]
        );
        root.getChildren().add(new Minimap(gameController::getMinimapSnapshot));

        renderController = new RenderController(
                injectables[InjectableTypes.CONFIG.ordinal()],
                injectables[InjectableTypes.COLOR.ordinal()],
                injectables[InjectableTypes.COLLISION.ordinal()],
                injectables[InjectableTypes.SCENE.ordinal()],
                injectables[InjectableTypes.USER_INPUT.ordinal()],
                injectables[InjectableTypes.SOUND.ordinal()]
        );

        Map.injectCollisionService(injectables[InjectableTypes.COLLISION.ordinal()]);
        Map.injectColorService(injectables[InjectableTypes.COLOR.ordinal()]);
        Map.injectConfigService(injectables[InjectableTypes.CONFIG.ordinal()]);
        Map.injectSceneService(injectables[InjectableTypes.SCENE.ordinal()]);
        Map.injectSoundService(injectables[InjectableTypes.SOUND.ordinal()]);

        SceneService sceneService = (SceneService) injectables[InjectableTypes.SCENE.ordinal()];
        if (skipIntro) {
            // The intermission uses the previous scene to select the next floor.
            sceneService.changeScene(SceneType.INTERMISSION, SceneType.INTRO_CUTSCENE);
        } else {
            sceneService.changeScene(SceneType.TITLE);
        }
        renderController.startRendering();
        gameController.initializeLoop();
    }

    public static void exit() {
        renderController.stopRendering();

        for (Injectable injectable : injectables)
            injectable.stopService();

        System.exit(0);
    }
}
