use ab_glyph::{Font, FontArc, ScaleFont};
use image::{DynamicImage, Rgb, RgbImage};
use nexora::Ledger;

#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Listing {
    card: String,
    title: String,
    price: String,
    nickname: String,
    static_id: String,
    note: String,
    compact: bool,
}

impl Listing {
    pub fn generate(
        &self,
        ledger: &Ledger,
        server: &str,
        destination: Option<&std::path::Path>,
    ) -> Result<String, String> {
        if self.title.trim().is_empty()
            || !self
                .price
                .trim()
                .parse::<i64>()
                .is_ok_and(|value| value > 0)
            || self.title.chars().count() > 128
            || self.nickname.chars().count() > 64
            || self.static_id.chars().count() > 32
            || self.note.chars().count() > 512
        {
            return Err(
                "Укажите товар, целую положительную цену и описание до 512 символов".into(),
            );
        }
        if let Some(destination) = destination {
            let photo = if self.card.is_empty() {
                None
            } else {
                ledger
                    .card_photo(server, "trade", &self.card)
                    .map_err(|error| error.to_string())?
            };
            self.render(photo)?
                .save_with_format(destination, image::ImageFormat::Png)
                .map_err(|error| error.to_string())?;
        }
        Ok(self.text())
    }

    fn text(&self) -> String {
        let title = self.title.trim();
        let price = self.price.trim();
        let contact = self.contact();
        let note = self.note.trim();
        let mut text = if self.compact {
            format!("Продам {title} · ${price}")
        } else {
            format!("Продам {title}\nЦена ${price}")
        };
        for line in [contact.as_str(), note]
            .into_iter()
            .filter(|line| !line.is_empty())
        {
            text.push('\n');
            text.push_str(line);
        }
        text
    }

    fn contact(&self) -> String {
        let nickname = self.nickname.trim();
        let id = self.static_id.trim();
        match (nickname.is_empty(), id.is_empty()) {
            (true, true) => String::new(),
            (false, true) => nickname.into(),
            (true, false) => format!("Static ID {id}"),
            (false, false) => format!("{nickname} · Static ID {id}"),
        }
    }

    fn render(&self, photo: Option<DynamicImage>) -> Result<RgbImage, String> {
        let font = FontArc::try_from_slice(nexora::UI_FONT)
            .map_err(|_| "Не удалось открыть шрифт".to_owned())?;
        let mut card = RgbImage::new(960, 980);
        for (_, y, pixel) in card.enumerate_pixels_mut() {
            let shade = (y / 88) as u8;
            *pixel = Rgb([23 + shade, 24 + shade, 34 + shade]);
        }
        for y in 38..42 {
            for x in 48..912 {
                card.put_pixel(x, y, Rgb([177, 140, 244]));
            }
        }
        let light = Rgb([245, 240, 255]);
        let accent = Rgb([209, 185, 255]);
        let text_y = if let Some(photo) = photo {
            let thumbnail = photo.thumbnail(864, 420).into_rgb8();
            let x = i64::from((960 - thumbnail.width()) / 2);
            image::imageops::overlay(&mut card, &thumbnail, x, 64);
            82 + thumbnail.height()
        } else {
            82
        };
        let y = paint_text(&mut card, &font, self.title.trim(), 48.0, text_y, light, 2);
        let y = paint_text(
            &mut card,
            &font,
            &format!("${}", self.price.trim()),
            42.0,
            y,
            accent,
            1,
        );
        let contact = self.contact();
        let y = paint_text(&mut card, &font, &contact, 29.0, y, accent, 2);
        paint_text(&mut card, &font, self.note.trim(), 25.0, y, light, 6);
        Ok(card)
    }
}

fn paint_text(
    canvas: &mut RgbImage,
    font: &FontArc,
    text: &str,
    size: f32,
    top: u32,
    color: Rgb<u8>,
    max_lines: u32,
) -> u32 {
    if text.is_empty() {
        return top;
    }
    let scale = font.as_scaled(size);
    let width = |text: &str| {
        text.chars()
            .map(|ch| scale.h_advance(scale.glyph_id(ch)))
            .sum::<f32>()
    };
    let mut lines = Vec::new();
    let mut line = String::new();
    for character in text.chars() {
        if character == '\n' || width(&line) + scale.h_advance(scale.glyph_id(character)) > 856.0 {
            lines.push(std::mem::take(&mut line));
        }
        if character != '\n' {
            line.push(character);
        }
    }
    lines.push(line);
    if lines.len() > max_lines as usize {
        lines.truncate(max_lines as usize);
        if let Some(last) = lines.last_mut() {
            while width(last) > 832.0 {
                last.pop();
            }
            last.push('…');
        }
    }
    let mut y = top as f32 + scale.ascent();
    for line in lines {
        let mut x = 48.0;
        for ch in line.chars() {
            let id = scale.glyph_id(ch);
            let glyph = id.with_scale_and_position(size, ab_glyph::point(x, y));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|dx, dy, coverage| {
                    let px = bounds.min.x as i32 + dx as i32;
                    let py = bounds.min.y as i32 + dy as i32;
                    if px < 0 || py < 0 {
                        return;
                    }
                    if let Some(pixel) = canvas.get_pixel_mut_checked(px as u32, py as u32) {
                        for channel in 0..3 {
                            pixel[channel] = (f32::from(pixel[channel]) * (1.0 - coverage)
                                + f32::from(color[channel]) * coverage)
                                .round() as u8;
                        }
                    }
                });
            }
            x += scale.h_advance(id);
        }
        y += size * 1.14;
    }
    (y - scale.ascent()) as u32 + 12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_cyrillic_listing_with_opt_in_photo_and_contact() {
        let listing = Listing {
            title: "Набор деталей".into(),
            price: "15000".into(),
            nickname: "Тестер".into(),
            static_id: "00042".into(),
            note: "Описание товара".into(),
            ..Listing::default()
        };
        assert!(listing.text().contains("Тестер · Static ID 00042"));
        assert!(listing.text().contains("Цена $15000"));
        let photo = RgbImage::from_pixel(24, 16, Rgb([123, 32, 8]));
        let png = listing
            .render(Some(DynamicImage::ImageRgb8(photo)))
            .unwrap();
        assert_eq!(png.dimensions(), (960, 980));
        assert_eq!(*png.get_pixel(480, 68), Rgb([123, 32, 8]));
        assert!(png
            .rows()
            .any(|row| row.into_iter().any(|pixel| *pixel == Rgb([245, 240, 255]))));
    }
}
