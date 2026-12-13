use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use nexora::{photos, Ledger};
use std::{
    collections::HashMap,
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
    thumbnails: HashMap<uuid::Uuid, TextureHandle>,
}

impl PhotoPanel {
    pub fn use_database(&mut self, path: PathBuf) {
        self.database = Some(path);
    }

    pub fn thumbnail(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &Ledger,
        server: &str,
        entity: &str,
        card: &str,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(66.0, 52.0), egui::Sense::click());
        ui.painter()
            .rect_filled(rect, 9, egui::Color32::from_rgb(49, 53, 72));
        if self.thumbnails.len() >= 96 {
            self.thumbnails.clear();
        }
        let image = (|| {
            let root = self.database.as_ref()?.parent()?;
            let id = ledger.photo_id(server, entity, card).ok().flatten()?;
            if let std::collections::hash_map::Entry::Vacant(entry) = self.thumbnails.entry(id) {
                let rgba = photos::read_photo(root, id)
                    .ok()?
                    .thumbnail(132, 104)
                    .into_rgba8();
                let image = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                entry.insert(
                    ui.ctx()
                        .load_texture(id.to_string(), image, TextureOptions::LINEAR),
                );
            }
            self.thumbnails.get(&id).cloned()
        })();
        if let Some(image) = image {
            let size = image.size_vec2();
            let fit = (rect.width() / size.x).min(rect.height() / size.y);
            ui.painter().image(
                image.id(),
                egui::Rect::from_center_size(rect.center(), size * fit),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Фото",
                egui::FontId::proportional(12.0),
                super::theme::MUTED,
            );
        }
        response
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
