package edu.neumont.csc150.service;

import edu.neumont.csc150.model.enums.SceneType;

import java.util.LinkedHashSet;
import java.util.Set;

public class SceneService implements Injectable {
    private Set<OnSceneChange> triggerUpdatesOn;
    private SceneType scene;
    private SceneType previousScene;

    public void startService() {
        // The game controller registers first so it can load each scene before rendering starts.
        triggerUpdatesOn = new LinkedHashSet<>();
    }

    public void stopService() {
        triggerUpdatesOn = null;
    }

    public void changeScene(SceneType loadScene) {
        changeScene(loadScene, scene);
    }

    public void changeScene(SceneType loadScene, SceneType fromScene) {
        previousScene = fromScene;
        scene = loadScene;
        for (OnSceneChange trigger : triggerUpdatesOn)
            trigger.sceneChangeEvent(scene);
    }

    public SceneType getScene() {
        return scene;
    }

    public SceneType getPreviousScene() {
        return previousScene;
    }

    public void addOnSceneChange(OnSceneChange trigger) {
        triggerUpdatesOn.add(trigger);
    }
}
