use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use nexora::{photos, Ledger};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

#[derive(Clone)]
struct Card {
    server: String,
    entity: &'static str,
    id: String,
    title: String,
}

enum Input {
    Load,
    Pick,
    Clipboard,
    File(PathBuf),
    Bytes(Vec<u8>),
    Remove,
}

#[derive(Default)]
pub struct PhotoPanel {
    database: Option<PathBuf>,
    selected: Option<Card>,
    worker: Option<Receiver<nexora::Result<Option<ColorImage>>>>,
    texture: Option<TextureHandle>,
    message: String,
    enlarged: bool,
}

impl PhotoPanel {
    pub fn use_database(&mut self, path: PathBuf) {
        self.database = Some(path);
    }

    pub fn open(&mut self, server: &str, entity: &'static str, id: &str, title: &str) {
        if self.worker.is_some() {
            return;
        }
        self.selected = Some(Card {
            server: server.into(),
            entity,
            id: id.into(),
            title: title.into(),
        });
        self.texture = None;
        self.enlarged = false;
        self.message.clear();
        self.start(Input::Load);
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if let Some(worker) = &self.worker {
            match worker.try_recv() {
                Ok(Ok(image)) => {
                    self.texture = image.map(|value| {
                        ctx.load_texture("nexora-photo", value, TextureOptions::LINEAR)
                    });
                    self.worker = None;
                }
                Ok(Err(error)) => {
                    self.message = error.to_string();
                    self.worker = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.message = "Обработка прервана".into();
                    self.worker = None;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }
        let Some(card) = self.selected.as_ref() else {
            return;
        };
        let mut visible = true;
        let title = format!("Фото · {}", card.title);
        egui::Window::new(title)
            .id(egui::Id::new("nexora_image_panel"))
            .open(&mut visible)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(self.worker.is_none(), |ui| {
                        if ui.button("Выбрать файл").clicked() {
                            self.start(Input::Pick);
                        }
                        if ui.button("Вставить").clicked() {
                            self.start(Input::Clipboard);
                        }
                        if ui
                            .add_enabled(self.texture.is_some(), egui::Button::new("Удалить"))
                            .clicked()
                        {
                            self.start(Input::Remove);
                        }
                    });
                });
                ui.label("Перетащите PNG, JPEG или WebP сюда или нажмите Ctrl+V.");
                if let Some(texture) = &self.texture {
                    let size = texture.size_vec2();
                    let width: f32 = if self.enlarged { 760.0 } else { 300.0 };
                    let scale = (width / size.x.max(size.y)).min(1.0);
                    if ui
                        .add(
                            egui::Image::from_texture((texture.id(), size * scale))
                                .sense(egui::Sense::click()),
                        )
                        .clicked()
                    {
                        self.enlarged = !self.enlarged;
                    }
                }
                ui.label(&self.message);
                if self.worker.is_some() {
                    ui.spinner();
                    return;
                }
                if ctx.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::V)) {
                    self.start(Input::Clipboard);
                } else if ui.rect_contains_pointer(ui.max_rect()) {
                    let file = ctx.input(|input| input.raw.dropped_files.first().cloned());
                    if let Some(file) = file {
                        if let Some(path) = file.path {
                            self.start(Input::File(path));
                        } else if let Some(bytes) =
                            file.bytes.filter(|bytes| bytes.len() <= 16 * 1024 * 1024)
                        {
                            self.start(Input::Bytes(bytes.to_vec()));
                        }
                    }
                }
            });
        if !visible {
            self.selected = None;
            self.texture = None;
        }
    }

    fn start(&mut self, input: Input) {
        let (Some(database), Some(card)) = (self.database.clone(), self.selected.clone()) else {
            return;
        };
        if self.worker.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("nexora-image".into())
            .spawn(move || {
                let outcome = (|| {
                    let root = database.parent().ok_or(nexora::Error::InvalidEntry)?;
                    let mut store = Ledger::open(&database)?;
                    let mut current = store.photo_id(&card.server, card.entity, &card.id)?;
                    let image = match input {
                        Input::Load => None,
                        Input::Pick => select_file()
                            .map(|file| photos::load_file(&file))
                            .transpose()?,
                        Input::File(file) => Some(photos::load_file(&file)?),
                        Input::Bytes(bytes) => Some(photos::decode(&bytes)?),
                        Input::Clipboard => Some(photos::paste()?),
                        Input::Remove => {
                            store.remove_photo(root, &card.server, card.entity, &card.id)?;
                            current = None;
                            None
                        }
                    };
                    if let Some(image) = image {
                        current = Some(store.replace_photo(
                            root,
                            &card.server,
                            card.entity,
                            &card.id,
                            image,
                        )?);
                    }
                    current
                        .map(|id| {
                            let rgba = photos::read_photo(root, id)?.into_rgba8();
                            Ok(ColorImage::from_rgba_unmultiplied(
                                [rgba.width() as usize, rgba.height() as usize],
                                rgba.as_raw(),
                            ))
                        })
                        .transpose()
                })();
                let _ = send.send(outcome);
            });
        if thread.is_ok() {
            self.worker = Some(receive);
            self.message.clear();
        } else {
            self.message = "Не удалось обработать изображение".into();
        }
    }
}

#[cfg(windows)]
fn select_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Изображения", &["png", "jpeg", "jpg", "webp"])
        .pick_file()
}

#[cfg(not(windows))]
fn select_file() -> Option<PathBuf> {
    None
}
