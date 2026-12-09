variable "WEB_IMAGE" {
  default = "i-cast-fireball-web:latest"
}

variable "LINUX_IMAGE" {
  default = "i-cast-fireball:latest"
}

group "default" {
  targets = ["web"]
}

group "linux" {
  targets = ["linux-image", "linux-appimage"]
}

target "web" {
  context = "."
  dockerfile = "Dockerfile.web"
  tags = [WEB_IMAGE]
}

target "_linux" {
  context = "."
  dockerfile = "Dockerfile"
  contexts = {
    bevy_ratatui = "../../PersonalProjects/bevy_ratatui"
    ratatui-alacritty-next = "../../PersonalProjects/ratatui-alacritty-next"
  }
}

target "linux-image" {
  inherits = ["_linux"]
  target = "runtime"
  tags = [LINUX_IMAGE]
  output = ["type=docker"]
}

target "linux-appimage" {
  inherits = ["_linux"]
  target = "artifact"
  output = ["type=local,dest=dist/linux"]
}
