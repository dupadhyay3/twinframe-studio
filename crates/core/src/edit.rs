use crate::{Crop, ItemId, Layout, Rect};

/// A point or distance in canvas pixels.
pub type Point = (f32, f32);

/// An item as the preview shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemBox {
    pub id: ItemId,
    /// Where the picture is, which can be smaller than the item's own box.
    pub rect: Rect,
    /// Degrees clockwise around the middle.
    pub rotation: f32,
}

/// What the mouse holds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Handle {
    Body,
    /// The direction of the corner from the middle: -1 or 1 on each axis.
    Corner(f32, f32),
}

/// A drag that started on an item (EDT-01).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grab {
    pub item: ItemId,
    handle: Handle,
    start: Point,
    rect: Rect,
    rotation: f32,
}

const CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

impl ItemBox {
    /// The smallest upright box around others.
    pub fn around(id: ItemId, boxes: &[Self]) -> Option<Self> {
        let corners = || boxes.iter().flat_map(Self::corners);
        let (x, y) = corners().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))?;
        let (right, bottom) = corners().reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))?;
        Some(Self {
            id,
            rect: Rect {
                x,
                y,
                width: right - x,
                height: bottom - y,
            },
            rotation: 0.0,
        })
    }

    fn middle(&self) -> Point {
        middle(self.rect)
    }

    /// The corners on the canvas, clockwise from the top left.
    pub fn corners(&self) -> [Point; 4] {
        CORNERS.map(|corner| self.corner(corner))
    }

    fn corner(&self, (right, down): (f32, f32)) -> Point {
        let half = (right * self.rect.width / 2.0, down * self.rect.height / 2.0);
        add(self.middle(), rotate(half, self.rotation))
    }

    fn contains(&self, point: Point) -> bool {
        let (x, y) = rotate(subtract(point, self.middle()), -self.rotation);
        x.abs() <= self.rect.width / 2.0 && y.abs() <= self.rect.height / 2.0
    }
}

impl Grab {
    /// Finds what is under the mouse. `items` go from back to front, without
    /// locked and hidden ones. The corners of the selected item come first,
    /// within `reach` canvas pixels.
    pub fn at(
        point: Point,
        items: &[ItemBox],
        selected: Option<ItemId>,
        reach: f32,
    ) -> Option<Self> {
        let grab = |item: &ItemBox, handle| Self {
            item: item.id,
            handle,
            start: point,
            rect: item.rect,
            rotation: item.rotation,
        };
        if let Some(item) = items.iter().find(|item| Some(item.id) == selected) {
            let near = CORNERS.into_iter().find(|&corner| {
                let (x, y) = subtract(point, item.corner(corner));
                x.abs() <= reach && y.abs() <= reach
            });
            if let Some((right, down)) = near {
                return Some(grab(item, Handle::Corner(right, down)));
            }
        }
        let item = items.iter().rev().find(|item| item.contains(point))?;
        Some(grab(item, Handle::Body))
    }

    /// The new place of the item while the mouse is at `point`. Moving snaps to
    /// the canvas within `snap` canvas pixels; zero turns that off.
    pub fn drag(&self, point: Point, layout: Layout, snap: f32) -> Rect {
        match self.handle {
            Handle::Body => self.moved(subtract(point, self.start), layout, snap),
            Handle::Corner(right, down) => self.resized(point, right, down),
        }
    }

    fn moved(&self, (dx, dy): Point, layout: Layout, snap: f32) -> Rect {
        let mut rect = Rect {
            x: self.rect.x + dx,
            y: self.rect.y + dy,
            ..self.rect
        };
        // The sides of a turned item are not where its box is.
        if self.rotation == 0.0 {
            let canvas = Rect::full(layout);
            rect.x = snapped(rect.x, rect.width, canvas.width, snap);
            rect.y = snapped(rect.y, rect.height, canvas.height, snap);
        }
        rect
    }

    /// Keeps the shape and the opposite corner.
    fn resized(&self, point: Point, right: f32, down: f32) -> Rect {
        let start = ItemBox {
            id: self.item,
            rect: self.rect,
            rotation: self.rotation,
        };
        let anchor = start.corner((-right, -down));
        let (x, y) = rotate(subtract(point, anchor), -self.rotation);
        let smallest = Rect::MIN_SIDE / self.rect.width.min(self.rect.height);
        let scale = (x * right / self.rect.width)
            .max(y * down / self.rect.height)
            .max(smallest);
        let (width, height) = (self.rect.width * scale, self.rect.height * scale);
        let half = (right * width / 2.0, down * height / 2.0);
        let (x, y) = add(anchor, rotate(half, self.rotation));
        Rect {
            x: x - width / 2.0,
            y: y - height / 2.0,
            width,
            height,
        }
    }
}

/// Moves one axis to the nearest edge or the middle of the canvas.
fn snapped(position: f32, size: f32, canvas: f32, snap: f32) -> f32 {
    [0.0, canvas - size, (canvas - size) / 2.0]
        .into_iter()
        .filter(|target| (target - position).abs() <= snap)
        .min_by(|a, b| (a - position).abs().total_cmp(&(b - position).abs()))
        .unwrap_or(position)
}

/// Where a picture of `size` source pixels is drawn inside an item's box. The
/// box itself if the size is not known yet.
pub fn picture_rect(rect: Rect, size: (u32, u32), crop: Crop) -> Rect {
    let width = size.0.saturating_sub(crop.left + crop.right) as f32;
    let height = size.1.saturating_sub(crop.top + crop.bottom) as f32;
    if width == 0.0 || height == 0.0 {
        return rect;
    }
    let scale = (rect.width / width).min(rect.height / height);
    let (width, height) = (width * scale, height * scale);
    Rect {
        x: rect.x + (rect.width - width) / 2.0,
        y: rect.y + (rect.height - height) / 2.0,
        width,
        height,
    }
}

/// Whether a picture of this size covers a whole layout, or almost.
pub fn fills(layout: Layout, size: (u32, u32)) -> bool {
    let full = Rect::full(layout);
    covers(layout, picture_rect(full, size, Crop::default()))
}

pub(crate) fn covers(layout: Layout, picture: Rect) -> bool {
    let full = Rect::full(layout);
    picture.width >= full.width * 0.95 && picture.height >= full.height * 0.95
}

/// Cuts more from two opposite sides, so that the picture fills `rect`.
pub fn crop_to_fill(size: (u32, u32), crop: Crop, rect: Rect) -> Crop {
    let width = size.0.saturating_sub(crop.left.saturating_add(crop.right));
    let height = size.1.saturating_sub(crop.top.saturating_add(crop.bottom));
    if width == 0 || height == 0 {
        return crop;
    }
    let shape = rect.width / rect.height;
    let across = width.saturating_sub((height as f32 * shape).round().max(1.0) as u32);
    let down = height.saturating_sub((width as f32 / shape).round().max(1.0) as u32);
    Crop {
        left: crop.left + across / 2,
        right: crop.right + across.div_ceil(2),
        top: crop.top + down / 2,
        bottom: crop.bottom + down.div_ceil(2),
    }
}

fn middle(rect: Rect) -> Point {
    (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}

fn subtract(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

/// Turns a vector clockwise, as the y axis points down.
pub(crate) fn rotate((x, y): Point, degrees: f32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Layout::Horizontal;

    const RECT: Rect = Rect {
        x: 100.0,
        y: 100.0,
        width: 400.0,
        height: 200.0,
    };

    fn item(id: u64, rotation: f32) -> ItemBox {
        ItemBox {
            id: ItemId(id),
            rect: RECT,
            rotation,
        }
    }

    fn close(a: Rect, b: Rect) -> bool {
        [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height]
            .iter()
            .all(|difference| difference.abs() < 0.01)
    }

    #[test]
    fn a_box_goes_around_turned_items() {
        let rect = Rect {
            x: 100.0,
            y: 100.0,
            width: 200.0,
            height: 100.0,
        };
        let boxes = [0.0, 90.0].map(|rotation| ItemBox {
            id: ItemId(1),
            rect,
            rotation,
        });
        let around = ItemBox::around(ItemId(2), &boxes).unwrap().rect;
        let expected = Rect {
            x: 100.0,
            y: 50.0,
            width: 200.0,
            height: 200.0,
        };
        assert!((around.x - expected.x).abs() < 0.01 && (around.y - expected.y).abs() < 0.01);
        assert!((around.width - expected.width).abs() < 0.01);
        assert!((around.height - expected.height).abs() < 0.01);
        assert_eq!(ItemBox::around(ItemId(2), &[]), None);
    }

    #[test]
    fn grabs_the_front_item() {
        let items = [item(1, 0.0), item(2, 0.0)];
        let grab = Grab::at((200.0, 200.0), &items, None, 10.0).unwrap();
        assert_eq!(grab.item, ItemId(2));
        assert_eq!(Grab::at((20.0, 20.0), &items, None, 10.0), None);
        // A corner of the selected item wins over the item in front.
        let grab = Grab::at((104.0, 96.0), &items, Some(ItemId(1)), 10.0).unwrap();
        assert_eq!(grab.item, ItemId(1));
    }

    #[test]
    fn a_turned_item_is_grabbed_where_it_is_shown() {
        let items = [item(1, 90.0)];
        assert!(Grab::at((300.0, 380.0), &items, None, 0.0).is_some());
        assert!(Grab::at((120.0, 200.0), &items, None, 0.0).is_none());
    }

    #[test]
    fn moving_snaps_to_the_canvas() {
        let grab = Grab::at((200.0, 200.0), &[item(1, 0.0)], None, 0.0).unwrap();
        let near_corner = grab.drag((105.0, 93.0), Horizontal, 10.0);
        assert_eq!((near_corner.x, near_corner.y), (0.0, 0.0));
        let near_middle = grab.drag((863.0, 200.0), Horizontal, 10.0);
        assert_eq!(near_middle.x, 760.0);
        assert_eq!(grab.drag((105.0, 93.0), Horizontal, 0.0).x, 5.0);
    }

    #[test]
    fn resizing_keeps_shape_and_opposite_corner() {
        let selected = Some(ItemId(1));
        let grab = Grab::at((500.0, 300.0), &[item(1, 0.0)], selected, 5.0).unwrap();
        let bigger = grab.drag((900.0, 320.0), Horizontal, 10.0);
        let wanted = Rect {
            width: 800.0,
            height: 400.0,
            ..RECT
        };
        assert!(close(bigger, wanted), "{bigger:?}");
        let tiny = grab.drag((0.0, 0.0), Horizontal, 10.0);
        assert_eq!(tiny.height, Rect::MIN_SIDE);

        let turned = item(1, 30.0);
        let [top_left, _, corner, _] = turned.corners();
        let grab = Grab::at(corner, &[turned], selected, 1.0).unwrap();
        let rect = grab.drag(add(corner, (50.0, 90.0)), Horizontal, 10.0);
        let after = ItemBox { rect, ..turned }.corners()[0];
        let moved = subtract(after, top_left);
        assert!(moved.0.abs() < 0.01 && moved.1.abs() < 0.01, "{moved:?}");
        assert!((rect.width / rect.height - 2.0).abs() < 0.001);
    }

    #[test]
    fn a_picture_is_centred_in_its_box() {
        let full = Rect::full(Layout::Vertical);
        let picture = picture_rect(full, (1920, 1080), Crop::default());
        assert!(close(
            picture,
            Rect {
                x: 0.0,
                y: 656.25,
                width: 1080.0,
                height: 607.5,
            }
        ));
        assert_eq!(picture_rect(full, (0, 0), Crop::default()), full);
        let crop = Crop {
            left: 1920,
            ..Crop::default()
        };
        assert_eq!(picture_rect(full, (1920, 1080), crop), full);
    }
}
