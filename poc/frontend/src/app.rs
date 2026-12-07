use iced::{
    theme,
    widget::{button, column, container, row, scrollable, space, text, text_input},
    Background, Border, Color, Element, Length, Task, Theme,
};
use serde::{Deserialize, Serialize};

use crate::api;

pub const API_BASE: &str = "http://127.0.0.1:3001";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub content: String,
}

#[derive(Default)]
pub struct App {
    messages: Vec<Message>,
    input: String,
    editing: Option<Draft>,
    status: Status,
}

#[derive(Debug, Clone)]
struct Draft {
    id: String,
    content: String,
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
    EditInputChanged(String),
    SaveEdit,
    CancelEdit,
    Delete(String),
    Loaded(Result<Vec<Message>, String>),
    Added(Result<Message, String>),
    Updated(Result<Message, String>),
    Deleted(Result<String, String>),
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
                if let Some(m) = self.messages.iter().find(|m| m.id == id) {
                    self.editing = Some(Draft {
                        id: m.id.clone(),
                        content: m.content.clone(),
                    });
                }
                Task::none()
            }
            Msg::EditInputChanged(value) => {
                if let Some(draft) = &mut self.editing {
                    draft.content = value;
                }
                Task::none()
            }
            Msg::CancelEdit => {
                self.editing = None;
                Task::none()
            }
            Msg::SaveEdit => {
                let Some(draft) = self.editing.as_ref() else {
                    return Task::none();
                };
                let content = draft.content.trim().to_string();
                if content.is_empty() {
                    return Task::none();
                }
                let id = draft.id.clone();
                self.status = Status::Loading;
                Task::perform(api::update(id, content), Msg::Updated)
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
            Msg::Updated(Ok(item)) => {
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == item.id) {
                    *m = item;
                }
                self.editing = None;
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
            | Msg::Updated(Err(e))
            | Msg::Deleted(Err(e)) => {
                self.status = Status::Error(e);
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Msg> {
        let header = row![
            text("Messages").size(28),
            space::horizontal(),
            button("Refresh").on_press(Msg::Refresh),
        ]
        .align_y(iced::Alignment::Center)
        .spacing(10);

        let input_row = row![
            text_input("Type a new message…", &self.input)
                .on_input(Msg::InputChanged)
                .on_submit(Msg::Submit)
                .padding(8)
                .style(input_style),
            button("Add").on_press(Msg::Submit),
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
        let is_editing = self.editing.as_ref().is_some_and(|d| d.id == m.id);
        if is_editing {
            let draft = self.editing.as_ref().expect("editing checked above");
            row![
                text_input("Message content…", &draft.content)
                    .on_input(Msg::EditInputChanged)
                    .on_submit(Msg::SaveEdit)
                    .padding(8)
                    .style(input_style),
                button("Save")
                    .on_press(Msg::SaveEdit)
                    .style(button::primary),
                button("Cancel").on_press(Msg::CancelEdit),
            ]
            .align_y(iced::Alignment::Center)
            .spacing(10)
            .padding(6)
            .into()
        } else {
            row![
                text(&m.content).width(Length::Fill),
                button("Edit").on_press(Msg::StartEdit(m.id.clone())),
                button("Delete")
                    .on_press(Msg::Delete(m.id.clone()))
                    .style(button::danger),
            ]
            .align_y(iced::Alignment::Center)
            .spacing(10)
            .padding(6)
            .into()
        }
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
            ..base.border
        },
        ..base
    }
}
