use iced::{
    Background, Border, Color, Element, Length, Point, Shadow, Size, Subscription, Task, Theme,
    Vector, mouse, theme,
    widget::{
        Stack, button, column, container, mouse_area, row, scrollable, space, text, text_input,
    },
};
use serde::{Deserialize, Serialize};

use crate::api;

pub const API_BASE: &str = "http://127.0.0.1:3001";
/// Shared corner radius for every widget with a border: buttons, text
/// inputs, and the floating edit windows.
pub const CORNER_RADIUS: f32 = 6.0;
const WINDOW_WIDTH: f32 = 420.0;
/// Visual-only; used when picking the initial position so the window
/// opens roughly centered on the page (iced can't measure the card
/// before layout).
const WINDOW_HEIGHT_ESTIMATE: f32 = 170.0;
const CASCADE_STEP: f32 = 28.0;
const OVERLAP_TOLERANCE: f32 = 10.0;
/// Fallback viewport until the first Resized/Opened event arrives.
const DEFAULT_VIEWPORT: Size = Size::new(1200.0, 800.0);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub content: String,
}

pub struct App {
    messages: Vec<Message>,
    input: String,
    editing: Vec<EditWindow>,
    next_window_id: u64,
    cursor: Point,
    viewport: Size,
    status: Status,
}

impl Default for App {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            input: String::new(),
            editing: Vec::new(),
            next_window_id: 0,
            cursor: Point::ORIGIN,
            viewport: DEFAULT_VIEWPORT,
            status: Status::default(),
        }
    }
}

#[derive(Debug, Clone)]
struct EditWindow {
    window_id: u64,
    message_id: String,
    content: String,
    pos: Point,
    /// Some(offset) while this window is being dragged: offset = cursor − pos
    /// at drag start, so the window keeps a constant offset from the cursor.
    drag_offset: Option<Vector>,
}

#[derive(Default, Debug, Clone)]
enum Status {
    #[default]
    Idle,
    Loading,
    Error(String),
}

#[derive(Debug, Clone)]
pub enum Msg {
    InputChanged(String),
    Refresh,
    Submit,
    StartEdit(String),
    EditInputChanged(u64, String),
    SaveEdit(u64),
    CancelEdit(u64),
    Delete(String),
    Loaded(Result<Vec<Message>, String>),
    Added(Result<Message, String>),
    Updated(u64, Result<Message, String>),
    Deleted(Result<String, String>),
    CursorMoved(Point),
    StartDrag(u64),
    EndDrag,
    ViewportResized(Size),
}

impl App {
    pub fn theme(&self) -> Theme {
        Theme::Nord
    }

    pub fn style(&self, theme: &Theme) -> theme::Style {
        theme::Style {
            background_color: Color::from_rgb8(0x31, 0x31, 0x33),
            text_color: theme.extended_palette().background.base.text,
        }
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        // Only publish CursorMoved while at least one edit window is open:
        // that's the only state in which we actually use the cursor
        // (dragging, or recording its position for a future StartDrag).
        // Skipping the publish otherwise avoids an update + view cycle on
        // every pointer move and keeps the browser's long-frame warnings
        // from firing while the user is just scrolling or clicking around
        // the list. `listen_with` takes a `fn` pointer (no closures), so
        // we pick between two filters instead of capturing state.
        if self.editing.is_empty() {
            iced::event::listen_with(filter_without_cursor)
        } else {
            iced::event::listen_with(filter_with_cursor)
        }
    }

    pub fn boot() -> (Self, Task<Msg>) {
        let state = Self {
            status: Status::Loading,
            ..Self::default()
        };
        (state, Task::perform(api::list(), Msg::Loaded))
    }

    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::InputChanged(value) => {
                self.input = value;
                Task::none()
            }
            Msg::Refresh => {
                self.status = Status::Loading;
                Task::perform(api::list(), Msg::Loaded)
            }
            Msg::Submit => {
                let content = self.input.trim().to_string();
                if content.is_empty() {
                    return Task::none();
                }
                self.input.clear();
                self.status = Status::Loading;
                Task::perform(api::create(content), Msg::Added)
            }
            Msg::StartEdit(id) => {
                // If a window for this message is already open, do nothing.
                if self.editing.iter().any(|ew| ew.message_id == id) {
                    return Task::none();
                }
                if let Some(m) = self.messages.iter().find(|m| m.id == id) {
                    let pos = self.next_window_pos();
                    let window_id = self.next_window_id;
                    self.next_window_id += 1;
                    self.editing.push(EditWindow {
                        window_id,
                        message_id: m.id.clone(),
                        content: m.content.clone(),
                        pos,
                        drag_offset: None,
                    });
                }
                Task::none()
            }
            Msg::EditInputChanged(wid, value) => {
                if let Some(ew) = self.editing.iter_mut().find(|ew| ew.window_id == wid) {
                    ew.content = value;
                }
                Task::none()
            }
            Msg::CancelEdit(wid) => {
                self.editing.retain(|ew| ew.window_id != wid);
                Task::none()
            }
            Msg::SaveEdit(wid) => {
                let Some(ew) = self.editing.iter().find(|ew| ew.window_id == wid) else {
                    return Task::none();
                };
                let content = ew.content.trim().to_string();
                if content.is_empty() {
                    return Task::none();
                }
                let message_id = ew.message_id.clone();
                self.status = Status::Loading;
                Task::perform(api::update(message_id, content), move |r| {
                    Msg::Updated(wid, r)
                })
            }
            Msg::Delete(id) => {
                self.status = Status::Loading;
                Task::perform(api::delete(id), Msg::Deleted)
            }
            Msg::Loaded(Ok(items)) => {
                self.messages = items;
                self.status = Status::Idle;
                Task::none()
            }
            Msg::Added(Ok(item)) => {
                self.messages.push(item);
                self.status = Status::Idle;
                Task::none()
            }
            Msg::Updated(wid, Ok(item)) => {
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == item.id) {
                    *m = item;
                }
                self.editing.retain(|ew| ew.window_id != wid);
                self.status = Status::Idle;
                Task::none()
            }
            Msg::Deleted(Ok(id)) => {
                self.messages.retain(|m| m.id != id);
                self.status = Status::Idle;
                Task::none()
            }
            Msg::Loaded(Err(e))
            | Msg::Added(Err(e))
            | Msg::Updated(_, Err(e))
            | Msg::Deleted(Err(e)) => {
                self.status = Status::Error(e);
                Task::none()
            }
            Msg::CursorMoved(p) => {
                self.cursor = p;
                for ew in self.editing.iter_mut() {
                    if let Some(offset) = ew.drag_offset {
                        ew.pos = Point::new(p.x - offset.x, p.y - offset.y);
                    }
                }
                Task::none()
            }
            Msg::StartDrag(wid) => {
                if let Some(ew) = self.editing.iter_mut().find(|ew| ew.window_id == wid) {
                    ew.drag_offset = Some(Vector::new(
                        self.cursor.x - ew.pos.x,
                        self.cursor.y - ew.pos.y,
                    ));
                }
                Task::none()
            }
            Msg::EndDrag => {
                for ew in self.editing.iter_mut() {
                    ew.drag_offset = None;
                }
                Task::none()
            }
            Msg::ViewportResized(size) => {
                self.viewport = size;
                Task::none()
            }
        }
    }

    /// Returns the position for a new window: centered on the viewport, or
    /// shifted by `CASCADE_STEP` down+right for every window already open
    /// at (or very close to) that spot.
    fn next_window_pos(&self) -> Point {
        let center = Point::new(
            ((self.viewport.width - WINDOW_WIDTH) / 2.0).max(0.0),
            ((self.viewport.height - WINDOW_HEIGHT_ESTIMATE) / 2.0).max(0.0),
        );
        let mut pos = center;
        while self.editing.iter().any(|ew| {
            (ew.pos.x - pos.x).abs() < OVERLAP_TOLERANCE
                && (ew.pos.y - pos.y).abs() < OVERLAP_TOLERANCE
        }) {
            pos.x += CASCADE_STEP;
            pos.y += CASCADE_STEP;
        }
        pos
    }

    pub fn view(&self) -> Element<'_, Msg> {
        let main = self.view_main();
        if self.editing.is_empty() {
            return main;
        }
        let mut layers: Vec<Element<'_, Msg>> = Vec::with_capacity(1 + self.editing.len());
        layers.push(main);
        for ew in &self.editing {
            layers.push(self.view_edit_window(ew));
        }
        Stack::with_children(layers).into()
    }

    fn view_main(&self) -> Element<'_, Msg> {
        let header = row![
            text("Messages").size(28),
            space::horizontal(),
            button("Refresh")
                .on_press(Msg::Refresh)
                .style(button_primary),
        ]
        .align_y(iced::Alignment::Center)
        .spacing(10);

        let input_row = row![
            text_input("Type a new message…", &self.input)
                .on_input(Msg::InputChanged)
                .on_submit(Msg::Submit)
                .padding(8)
                .style(input_style),
            button("Add").on_press(Msg::Submit).style(button_primary),
        ]
        .align_y(iced::Alignment::Center)
        .spacing(10);

        let list: Element<'_, Msg> = if self.messages.is_empty() {
            text("No messages yet. Add one above.").into()
        } else {
            let items = self
                .messages
                .iter()
                .map(|m| self.view_row(m))
                .collect::<Vec<_>>();
            scrollable(column(items).spacing(4))
                .height(Length::Fill)
                .into()
        };

        let status_line: Element<'_, Msg> = match &self.status {
            Status::Idle => text(format!("{} message(s)", self.messages.len()))
                .size(14)
                .into(),
            Status::Loading => text("Loading ...").size(14).into(),
            Status::Error(e) => text(format!("Error: {e}"))
                .size(14)
                .color(iced::Color::from_rgb(1.0, 0.4, 0.4))
                .into(),
        };

        let endpoint = text(format!("Back-end: {API_BASE}")).size(12);

        container(
            column![header, input_row, list, status_line, endpoint]
                .spacing(14)
                .padding(20),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_row<'a>(&'a self, m: &'a Message) -> Element<'a, Msg> {
        row![
            text(&m.content).width(Length::Fill),
            button("Edit")
                .on_press(Msg::StartEdit(m.id.clone()))
                .style(button_primary),
            button("Delete")
                .on_press(Msg::Delete(m.id.clone()))
                .style(button_danger),
        ]
        .align_y(iced::Alignment::Center)
        .spacing(10)
        .padding(6)
        .into()
    }

    fn view_edit_window<'a>(&'a self, ew: &'a EditWindow) -> Element<'a, Msg> {
        let wid = ew.window_id;
        let body = column![
            text("Edit message").size(16),
            text_input("Message content…", &ew.content)
                .on_input(move |s| Msg::EditInputChanged(wid, s))
                .on_submit(Msg::SaveEdit(wid))
                .padding(8)
                .style(input_style),
            row![
                space::horizontal(),
                button("Cancel")
                    .on_press(Msg::CancelEdit(wid))
                    .style(button_primary),
                button("Save")
                    .on_press(Msg::SaveEdit(wid))
                    .style(button_primary),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .padding(16);

        let window = container(body).width(WINDOW_WIDTH).style(window_style);

        // Wrap the whole window in `mouse_area`: inner widgets (buttons,
        // text_input) capture clicks first, so dragging only starts when
        // the press hits empty space in the window.
        let draggable = mouse_area(window)
            .on_press(Msg::StartDrag(wid))
            .on_release(Msg::EndDrag)
            .interaction(mouse::Interaction::Grab);

        // `stack` fills the viewport; padding the outer container shifts
        // the inner window to (ew.pos.x, ew.pos.y).
        container(draggable)
            .padding(iced::Padding::default().top(ew.pos.y).left(ew.pos.x))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn filter_with_cursor(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Msg> {
    match event {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
            Some(Msg::CursorMoved(position))
        }
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Msg::EndDrag)
        }
        iced::Event::Window(iced::window::Event::Resized(size)) => {
            Some(Msg::ViewportResized(size))
        }
        iced::Event::Window(iced::window::Event::Opened { size, .. }) => {
            Some(Msg::ViewportResized(size))
        }
        _ => None,
    }
}

fn filter_without_cursor(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Msg> {
    match event {
        iced::Event::Window(iced::window::Event::Resized(size)) => {
            Some(Msg::ViewportResized(size))
        }
        iced::Event::Window(iced::window::Event::Opened { size, .. }) => {
            Some(Msg::ViewportResized(size))
        }
        _ => None,
    }
}

fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let base = text_input::default(theme, status);
    text_input::Style {
        background: Background::Color(Color::from_rgb8(0x3a, 0x3a, 0x3c)),
        border: Border {
            color: match status {
                text_input::Status::Focused { .. } => theme.extended_palette().primary.strong.color,
                _ => Color::from_rgb8(0x4a, 0x4a, 0x4c),
            },
            radius: CORNER_RADIUS.into(),
            ..base.border
        },
        ..base
    }
}

fn button_primary(theme: &Theme, status: button::Status) -> button::Style {
    with_button_radius(button::primary(theme, status))
}

fn button_danger(theme: &Theme, status: button::Status) -> button::Style {
    with_button_radius(button::danger(theme, status))
}

fn with_button_radius(style: button::Style) -> button::Style {
    button::Style {
        border: Border {
            radius: CORNER_RADIUS.into(),
            ..style.border
        },
        ..style
    }
}

fn window_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x3a, 0x3a, 0x3c))),
        border: Border {
            color: Color::from_rgb8(0x55, 0x55, 0x58),
            width: 1.0,
            radius: CORNER_RADIUS.into(),
        },
        // Equal-edge shadow: zero offset + blur radius radiates the shadow
        // evenly around the window.
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::ZERO,
            blur_radius: 22.0,
        },
        ..container::Style::default()
    }
}
