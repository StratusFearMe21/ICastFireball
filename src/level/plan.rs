use super::{EnemyKind, Picture, WALL_HEIGHT};
use avian3d::prelude::Collider;
use bevy::prelude::Vec3;
use roxmltree::{Document, Node};
use svgtypes::{PathParser, PathSegment, Transform};

const SVG: &str = "http://www.w3.org/2000/svg";
const INKSCAPE: &str = "http://www.inkscape.org/namespaces/inkscape";
const TOLERANCE: f64 = 1e-6;

type Point = [f32; 2];
type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub(super) struct Level {
    pub walls: Vec<Rectangle>,
    pub joins: Vec<WallJoin>,
    player: Option<Point>,
    pub goblins: Vec<(EnemyKind, Point)>,
    pub knight: Option<Point>,
    pub doors: Vec<(Point, f32)>,
    pub paintings: Vec<(Rectangle, Picture, f32)>,
}

pub(super) struct Rectangle {
    pub center: Point,
    pub angle: f32,
    pub size: Point,
}

pub(super) struct WallJoin {
    pub position: Vec3,
    pub collider: Collider,
}

pub(super) fn parse(svg: &str) -> Result<Level> {
    let document = Document::parse(svg).map_err(|error| error.to_string())?;
    let root = document.root_element();
    if !root.has_tag_name((SVG, "svg")) {
        return Err("expected an SVG document".into());
    }

    let mut level = Level::default();
    let root_transform = transform(root, Transform::default())?;
    for group in root.children().filter(|node| node.has_tag_name((SVG, "g"))) {
        let layer = group.attribute("id").unwrap_or_default();
        if matches!(
            layer,
            "walls" | "player" | "enemies" | "doors" | "paintings"
        ) {
            level.read_layer(layer, group, root_transform)?;
        }
    }
    if level.player.is_none() {
        return Err("expected a player spawn in the player layer".into());
    }
    Ok(level)
}

impl Level {
    pub(super) fn player(&self) -> Point {
        self.player.expect("validated player spawn")
    }

    fn read_layer(&mut self, layer: &str, group: Node, parent: Transform) -> Result<()> {
        let group_transform = transform(group, parent)?;
        for node in group.children().filter(Node::is_element) {
            if node.has_tag_name((SVG, "g")) {
                self.read_layer(layer, node, group_transform)?;
            } else if !node.has_tag_name((SVG, "title")) && !node.has_tag_name((SVG, "desc")) {
                let item = node.attribute("id").unwrap_or(node.tag_name().name());
                self.read_object(layer, node, group_transform)
                    .map_err(|error| format!("{layer}/{item}: {error}"))?;
            }
        }
        Ok(())
    }

    fn read_object(&mut self, layer: &str, node: Node, parent: Transform) -> Result<()> {
        let transform = transform(node, parent)?;
        match layer {
            "walls" if node.has_tag_name((SVG, "path")) => self.wall_path(node, transform)?,
            "walls" => self.walls.push(rectangle(node, transform)?),
            "paintings" => {
                let image = node.attribute((INKSCAPE, "label")).unwrap_or_default();
                if image.is_empty() || image.contains(['/', '\\']) {
                    return Err("set the object label to a gallery image filename".into());
                }
                self.paintings.push((
                    rectangle(node, transform)?,
                    Picture::from_path(&format!("images/gallery/{image}"))
                        .ok_or_else(|| format!("unknown gallery picture {image}"))?,
                    positive(number(node, "data-height", None)?)?,
                ));
            }
            "player" => set_spawn(&mut self.player, marker(node, transform)?, "player")?,
            "enemies" => {
                let center = marker(node, transform)?;
                match node.attribute((INKSCAPE, "label")) {
                    Some("Ranger") => self.goblins.push((EnemyKind::Ranger, center)),
                    Some("Paladin") => self.goblins.push((EnemyKind::Paladin, center)),
                    Some("Knight") => set_spawn(&mut self.knight, center, "knight")?,
                    _ => return Err("set the object label to Ranger, Paladin, or Knight".into()),
                }
            }
            "doors" => {
                let center = marker(node, transform)?;
                let (x, y) = axes(transform)?;
                let [rx, ry] = if node.has_tag_name((SVG, "circle")) {
                    [number(node, "r", None)?; 2]
                } else {
                    [number(node, "rx", None)?, number(node, "ry", None)?]
                };
                let (width, height) = (positive(rx * x)?, positive(ry * y)?);
                if (width - height).abs() > width.max(height) * TOLERANCE as f32 {
                    return Err("a door trigger must be circular".into());
                }
                self.doors.push((center, width));
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn wall_path(&mut self, node: Node, transform: Transform) -> Result<()> {
        let (scale_x, scale_y) = axes(transform)?;
        if (scale_x - scale_y).abs() > scale_x.max(scale_y) * TOLERANCE {
            return Err("use uniform scaling for wall paths".into());
        }
        if property(node, "stroke-linecap").unwrap_or("butt") != "butt"
            || property(node, "stroke-linejoin") != Some("bevel")
        {
            return Err("wall paths use butt caps and bevel joins".into());
        }
        let width = property(node, "stroke-width").ok_or("missing stroke-width")?;
        let width = width.strip_suffix("px").unwrap_or(width);
        let width = positive(width.parse::<f64>().map_err(|_| "invalid stroke-width")? * scale_x)?;
        let mut run = Vec::new();
        let mut cursor = [0.0, 0.0];
        let mut start = cursor;
        let data = node.attribute("d").ok_or("missing path data")?;
        for segment in PathParser::from(data) {
            let (absolute, x, y, start_run) = match segment.map_err(|error| error.to_string())? {
                PathSegment::MoveTo { abs, x, y } => (abs, Some(x), Some(y), true),
                PathSegment::LineTo { abs, x, y } => (abs, Some(x), Some(y), false),
                PathSegment::HorizontalLineTo { abs, x } => (abs, Some(x), None, false),
                PathSegment::VerticalLineTo { abs, y } => (abs, None, Some(y), false),
                PathSegment::ClosePath { .. } => {
                    self.wall_run(&run, width, true)?;
                    run.clear();
                    cursor = start;
                    continue;
                }
                _ => return Err("wall paths must use straight segments".into()),
            };
            if start_run && !run.is_empty() {
                self.wall_run(&run, width, false)?;
                run.clear();
            }
            if !start_run && run.is_empty() {
                run.push(point(transform, cursor[0], cursor[1])?);
            }
            for (value, next) in cursor.iter_mut().zip([x, y]) {
                if let Some(next) = next {
                    *value = if absolute { next } else { *value + next };
                }
            }
            if start_run {
                start = cursor;
            }
            run.push(point(transform, cursor[0], cursor[1])?);
        }
        if !run.is_empty() {
            self.wall_run(&run, width, false)?;
        }
        if data.trim().is_empty() {
            return Err("expected a wall path with at least one segment".into());
        }
        Ok(())
    }

    fn wall_run(&mut self, points: &[Point], width: f32, closed: bool) -> Result<()> {
        let points = if closed && points.len() > 1 && points.first() == points.last() {
            &points[..points.len() - 1]
        } else {
            points
        };
        if points.len() < if closed { 3 } else { 2 } {
            return Err("wall path has too few vertices".into());
        }
        let count = if closed {
            points.len()
        } else {
            points.len() - 1
        };
        let mut directions = Vec::with_capacity(count);
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)).take(count) {
            let dx = f64::from(b[0]) - f64::from(a[0]);
            let dz = f64::from(b[1]) - f64::from(a[1]);
            let length = dx.hypot(dz);
            directions.push([dx / length, dz / length]);
            self.walls.push(Rectangle {
                center: [
                    finite(f64::from(a[0]) + dx / 2.0)?,
                    finite(f64::from(a[1]) + dz / 2.0)?,
                ],
                angle: dz.atan2(dx).to_degrees() as f32,
                size: [positive(length)?, width],
            });
        }
        let first = usize::from(!closed);
        for (i, &[x, z]) in points.iter().enumerate().take(count).skip(first) {
            let [ax, az] = directions[(i + count - 1) % count];
            let [bx, bz] = directions[i];
            let turn = ax * bz - az * bx;
            if turn.abs() <= TOLERANCE {
                if ax * bx + az * bz < 0.0 {
                    return Err("a wall path cannot double back at a vertex".into());
                }
                continue;
            }
            // The two segment rectangles overlap inside the turn. This triangle fills the outside.
            let radius = f64::from(width) * 0.5 * turn.signum();
            let outside = |dx, dz| -> Result<Point> {
                Ok([
                    finite(f64::from(x) + dz * radius)?,
                    finite(f64::from(z) - dx * radius)?,
                ])
            };
            let triangle = [[x, z], outside(ax, az)?, outside(bx, bz)?];
            if triangle[0] == triangle[1]
                || triangle[0] == triangle[2]
                || triangle[1] == triangle[2]
            {
                return Err("wall join is too small at these coordinates".into());
            }
            let points = triangle
                .iter()
                .flat_map(|&[px, pz]| {
                    [-WALL_HEIGHT / 2.0, WALL_HEIGHT / 2.0].map(|y| Vec3::new(px - x, y, pz - z))
                })
                .collect();
            let collider = Collider::convex_hull(points)
                .ok_or("wall join is too small at these coordinates")?;
            self.joins.push(WallJoin {
                position: Vec3::new(x, 0.0, z),
                collider,
            });
        }
        Ok(())
    }
}

fn set_spawn(slot: &mut Option<Point>, center: Point, name: &str) -> Result<()> {
    if slot.replace(center).is_some() {
        return Err(format!("expected only one {name} spawn per floor"));
    }
    Ok(())
}

fn rectangle(node: Node, transform: Transform) -> Result<Rectangle> {
    if !node.has_tag_name((SVG, "rect")) {
        return Err("expected a rectangle".into());
    }
    if number(node, "rx", Some(0.0))? != 0.0 || number(node, "ry", Some(0.0))? != 0.0 {
        return Err("use square corners for rectangles".into());
    }
    let width = number(node, "width", None)?;
    let depth = number(node, "height", None)?;
    let x = number(node, "x", Some(0.0))? + width / 2.0;
    let y = number(node, "y", Some(0.0))? + depth / 2.0;
    let (scale_x, scale_y) = axes(transform)?;
    Ok(Rectangle {
        center: point(transform, x, y)?,
        angle: (-transform.b.atan2(transform.a).to_degrees()) as f32,
        size: [positive(width * scale_x)?, positive(depth * scale_y)?],
    })
}

fn marker(node: Node, transform: Transform) -> Result<Point> {
    if !node.has_tag_name((SVG, "circle")) && !node.has_tag_name((SVG, "ellipse")) {
        return Err("expected a circle or ellipse".into());
    }
    point(
        transform,
        number(node, "cx", Some(0.0))?,
        number(node, "cy", Some(0.0))?,
    )
}

fn point(t: Transform, x: f64, y: f64) -> Result<Point> {
    Ok([
        finite(t.a * x + t.c * y + t.e)?,
        finite(-(t.b * x + t.d * y + t.f))?,
    ])
}

fn axes(t: Transform) -> Result<(f64, f64)> {
    let (x, y) = (t.a.hypot(t.b), t.c.hypot(t.d));
    let dot = (t.a / x) * (t.c / y) + (t.b / x) * (t.d / y);
    if !dot.is_finite() || dot.abs() > TOLERANCE {
        return Err("use a nondegenerate shape with perpendicular axes, without skew".into());
    }
    Ok((x, y))
}

fn transform(node: Node, t: Transform) -> Result<Transform> {
    let local = node.attribute("transform").unwrap_or_default();
    let s: Transform = local
        .parse()
        .map_err(|error| format!("invalid transform {local:?}: {error}"))?;
    Ok(Transform::new(
        t.a * s.a + t.c * s.b,
        t.b * s.a + t.d * s.b,
        t.a * s.c + t.c * s.d,
        t.b * s.c + t.d * s.d,
        t.a * s.e + t.c * s.f + t.e,
        t.b * s.e + t.d * s.f + t.f,
    ))
}

fn property<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.ancestors().find_map(|element| {
        element
            .attribute("style")
            .and_then(|style| {
                style.split(';').rev().find_map(|declaration| {
                    let (key, value) = declaration.split_once(':')?;
                    (key.trim() == name).then(|| value.trim())
                })
            })
            .or_else(|| element.attribute(name).map(str::trim))
    })
}

fn number(node: Node, name: &str, default: Option<f64>) -> Result<f64> {
    match node.attribute(name) {
        Some(value) => value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("{name} must be a finite number in SVG user units")),
        None => default.ok_or_else(|| format!("missing {name}")),
    }
}

fn finite(value: f64) -> Result<f32> {
    let value = value as f32;
    if value.is_finite() {
        Ok(value)
    } else {
        Err("geometry is outside the supported coordinate range".into())
    }
}

fn positive(value: f64) -> Result<f32> {
    let value = finite(value)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err("shape dimensions must be positive".into())
    }
}
