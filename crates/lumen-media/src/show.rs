//! Producer side of the inline object contract. All decoding runs in the caller.
use crate::{document, math, media};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::RgbaImage;
use lumen_protocol::{ObjectInfo, ObjectKind, ShowPacket, CELL_H, CELL_W};
use std::{io::Write, path::PathBuf};

const INK: &str = "#dbe6e3";
pub struct Display {
    root: PathBuf,
    columns: u16,
    rows: u16,
    font: Option<String>,
}
impl Display {
    pub fn current() -> Result<Self, String> {
        use std::io::IsTerminal;
        if !matches!(
            std::env::var("TERM_PROGRAM").as_deref(),
            Ok(lumen_protocol::TERMINAL_NAME | lumen_protocol::compat::LEGACY_TERMINAL)
        ) || !std::io::stdout().is_terminal()
        {
            return Err("Open a Lumen pane and write directly to its terminal".into());
        }
        let root = PathBuf::from(
            std::env::var_os("LUMEN_MEDIA_DIR").ok_or("Missing Lumen media directory")?,
        );
        let (columns, rows) = lumen_platform::output_dimensions().unwrap_or((80, 24));
        let font = std::fs::read(root.join("display-font.json"))
            .ok()
            .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
            .and_then(|data| {
                data["font"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            });
        Ok(Self {
            root,
            columns: columns.saturating_sub(3).clamp(1, 497),
            rows: rows.saturating_sub(3).clamp(1, 297),
            font,
        })
    }

    /// Write the row reservations first. This also works at the bottom margin,
    /// where the terminal scrolls before the last row is emitted.
    pub fn publish(
        &self,
        pixels: RgbaImage,
        density: f32,
        object: ObjectInfo,
    ) -> Result<(), String> {
        if !object.valid() || !density.is_finite() || density <= 0. || pixels.is_empty() {
            return Err("Invalid display object".into());
        }
        let scale = (1. / density)
            .min(f32::from(self.columns) * CELL_W / pixels.width() as f32)
            .min(f32::from(self.rows) * CELL_H / pixels.height() as f32);
        let columns = (pixels.width() as f32 * scale / CELL_W).ceil().max(1.) as u16;
        let rows = (pixels.height() as f32 * scale / CELL_H).ceil().max(1.) as u16;
        let packet = ShowPacket {
            v: 1,
            columns,
            rows,
            object,
            asset: media::transfer(&self.root, pixels)?,
        };
        let encoded = STANDARD.encode(serde_json::to_vec(&packet).map_err(|e| e.to_string())?);
        let marker = "\r\x1b[38;2;73;125;113m│\x1b[0m";
        let mut message = format!("{marker}\n").repeat(usize::from(rows - 1));
        message.push_str(&format!("{marker}\x1b]777;lumen;show;{encoded}\x07\r\n"));
        let mut out = std::io::stdout().lock();
        out.write_all(message.as_bytes())
            .and_then(|_| out.flush())
            .map_err(|error| {
                let _ = std::fs::remove_file(self.root.join(packet.asset));
                error.to_string()
            })
    }

    pub fn math(&self, source: &str) -> Result<(), String> {
        self.block(
            &document::Block {
                kind: document::Kind::Math,
                source: source.to_string(),
            },
            None,
        )
    }

    pub fn block(&self, block: &document::Block, origin: Option<String>) -> Result<(), String> {
        let width = (f32::from(self.columns) * CELL_W / 1.5) as u32;
        let rgba = document::render(block, width, self.font.as_deref())?;
        let (kind, source) = match block.kind {
            document::Kind::Heading(_) => (ObjectKind::Heading, block.source.clone()),
            document::Kind::Code => (ObjectKind::Code, block.source.clone()),
            document::Kind::Math => (ObjectKind::Math, block.source.clone()),
            document::Kind::Paragraph => (ObjectKind::Paragraph, block.source.clone()),
            document::Kind::Table => {
                let data: serde_json::Value =
                    serde_json::from_str(&block.source).map_err(|e| e.to_string())?;
                let rows: Vec<Vec<String>> =
                    serde_json::from_value(data["rows"].clone()).map_err(|e| e.to_string())?;
                (
                    ObjectKind::Table,
                    rows.iter()
                        .map(|row| row.join("\t"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            }
        };
        self.publish(
            rgba,
            1.25,
            ObjectInfo {
                kind,
                source,
                origin,
            },
        )
    }

    pub fn image(&self, path: &std::path::Path, page: u32) -> Result<(), String> {
        let mut data = media::decode(path, page)?;
        let frame = &data.info.frames[0];
        let pixels = RgbaImage::from_raw(frame.width, frame.height, data.pixels.remove(0))
            .ok_or("Invalid image dimensions")?;
        let pdf = path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"));
        let source = path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        let source = source.strip_prefix(r"\\?\").unwrap_or(&source).to_owned();
        let origin = pdf.then(|| {
            format!(
                "{} · {}/{}",
                path.display(),
                data.info.page,
                data.info.pages
            )
        });
        self.publish(
            pixels,
            1.,
            ObjectInfo {
                kind: if pdf {
                    ObjectKind::Pdf
                } else {
                    ObjectKind::Image
                },
                source,
                origin,
            },
        )
    }

    pub fn data(
        &self,
        source: &str,
        delimiter: u8,
        plot: bool,
        origin: Option<String>,
    ) -> Result<(), String> {
        let rows = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(false)
            .from_reader(source.as_bytes())
            .records()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        if rows.is_empty() {
            return Err("Expected non-empty data".into());
        }
        let (kind, pixels) = if plot {
            (ObjectKind::Plot, chart(&rows, self.font.as_deref())?)
        } else {
            if rows.len() > 40 || rows[0].len() > 12 {
                return Err("Table preview supports up to 40 rows and 12 columns".into());
            }
            let mut cells = String::new();
            for (row, record) in rows.iter().enumerate() {
                for cell in record {
                    let quoted = serde_json::to_string(cell).map_err(|e| e.to_string())?;
                    let style = if row == 0 {
                        "weight: \"bold\", fill: rgb(\"#9cdac1\"),"
                    } else {
                        ""
                    };
                    cells.push_str(&format!("[#text({style}{quoted})],"));
                }
            }
            let typ = format!("#set page(width:auto, height:auto, margin:5pt,fill:none)\n#set text(font:{},size:12pt,fill:rgb(\"{INK}\"))\n#table(columns:{},stroke:0.5pt+rgb(\"#4a625d\"),inset:5pt,{cells})",
                math::text_fonts(self.font.as_deref()), rows[0].len());
            (
                ObjectKind::Table,
                math::rasterize_scaled(typ, self.font.as_deref(), 2.)?,
            )
        };
        self.publish(
            pixels,
            1.4,
            ObjectInfo {
                kind,
                source: source.to_string(),
                origin,
            },
        )
    }
}

/// Geometry is shared by the plot renderer and the native sample inspector.
/// Keep original values so the inspector does not round-trip through pixels.
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub position: [f32; 2],
}
struct Plot {
    samples: Vec<Sample>,
    xmin: f64,
    ymin: f64,
    dx: f64,
    dy: f64,
}
pub fn plot_samples(source: &str) -> Result<Vec<Sample>, String> {
    if source.len() > 65536 {
        return Err("Plot source exceeds 64 KiB".into());
    }
    let delimiter = if source.lines().next().is_some_and(|s| s.contains('\t')) {
        b'\t'
    } else {
        b','
    };
    let rows = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .from_reader(source.as_bytes())
        .records()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(plot(&rows)?.samples)
}
fn plot(records: &[csv::StringRecord]) -> Result<Plot, String> {
    if records.is_empty() || !(1..=2).contains(&records[0].len()) || records.len() > 4097 {
        return Err("Plot expects a y column or x,y pairs (up to 4096 samples)".into());
    }
    let number = |s: &str| s.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    let mut points = Vec::new();
    for (i, entry) in records.iter().enumerate() {
        let x = if entry.len() == 2 {
            number(&entry[0])
        } else {
            Some(points.len() as f64)
        };
        let y = number(&entry[entry.len() - 1]);
        if let (Some(x), Some(y)) = (x, y) {
            points.push((x, y));
        } else if i != 0
            || !entry
                .iter()
                .all(|s| number(s).is_none() && s.chars().any(char::is_alphabetic))
        {
            return Err(format!("Expected finite numeric data in record {}", i + 1));
        }
    }
    if !(2..=4096).contains(&points.len()) {
        return Err("Plot requires 2 to 4096 samples".into());
    }
    let (mut xmin, mut xmax, mut ymin, mut ymax) =
        (points[0].0, points[0].0, points[0].1, points[0].1);
    for &(x, y) in &points {
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    let (dx, dy) = (xmax - xmin, ymax - ymin);
    if !dx.is_finite() || !dy.is_finite() {
        return Err("Data range overflow".into());
    }
    let norm = |value: f64, minimum: f64, span: f64| {
        if span == 0. {
            0.5
        } else {
            (value - minimum) / span
        }
    };
    let samples = points
        .into_iter()
        .map(|(x, y)| Sample {
            x,
            y,
            position: [
                ((65. + 390. * norm(x, xmin, dx)) / 490.) as f32,
                ((212. - 196. * norm(y, ymin, dy)) / 246.) as f32,
            ],
        })
        .collect();
    Ok(Plot {
        samples,
        xmin,
        ymin,
        dx,
        dy,
    })
}

fn chart(records: &[csv::StringRecord], font: Option<&str>) -> Result<RgbaImage, String> {
    use std::fmt::Write;
    let Plot {
        samples,
        xmin,
        ymin,
        dx,
        dy,
    } = plot(records)?;
    let mut body = format!("#set page(width: 490pt, height: 246pt, margin: 0pt, fill: rgb(\"#182224\"))\n#set text(font:{},size:10pt,fill:rgb(\"#b4c8c3\"))\n",math::text_fonts(font));
    for i in 0..=4 {
        let f = i as f64 / 4.;
        let y = 212. - 196. * f;
        let x = 65. + 390. * f;
        writeln!(
            body,
            "#place(top+left,dx:65pt,dy:{y}pt,line(length:390pt,stroke:0.4pt+rgb(\"#334641\")))"
        )
        .unwrap();
        if dy > 0. || i == 2 {
            writeln!(
                body,
                "#place(top+left,dx:4pt,dy:{}pt,text(\"{}\"))",
                y - 4.,
                tick(ymin + f * dy)
            )
            .unwrap();
        }
        if dx > 0. || i == 2 {
            writeln!(
                body,
                "#place(top+left,dx:{}pt,dy:222pt,text(\"{}\"))",
                x - 8.,
                tick(xmin + f * dx)
            )
            .unwrap();
        }
    }
    body.push_str("#place(top+left, path(closed:false, stroke:1.6pt+rgb(\"#8de2bb\"),");
    for sample in samples {
        write!(
            body,
            "({:.3}pt,{:.3}pt),",
            sample.position[0] * 490.,
            sample.position[1] * 246.
        )
        .unwrap();
    }
    body.push_str("))");
    math::rasterize_scaled(body, font, 2.)
}

fn tick(n: f64) -> String {
    if n != 0. && !(0.001..10000.).contains(&n.abs()) {
        format!("{n:.1e}")
    } else {
        format!("{n:.3}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspector_uses_actual_unsorted_samples_and_constant_axes() {
        let data = plot_samples("x\ty\n2\t7\n0.5\t7\n1\t7").unwrap();
        assert_eq!((data[1].x, data[1].y), (0.5, 7.));
        assert_eq!(data[0].position[1], data[1].position[1]);
        assert!(data[0].position[0] > data[2].position[0]);
        assert_eq!(plot_samples("value\n3\n-2\n").unwrap()[1].x, 1.);
        for bad in ["", "x,y\n1,0", "1,2\n3,NaN", "1,2\n3", "1e308\n-1e308"] {
            assert!(plot_samples(bad).is_err());
        }
    }
    #[test]
    fn plot_renders_numeric_series_with_header_and_constant_values() {
        for input in ["z,value\n0,1\n1,1\n2,3\n", "score\n-2\n-2\n"] {
            let records = csv::ReaderBuilder::new()
                .has_headers(false)
                .from_reader(input.as_bytes())
                .records()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            let image = chart(&records, None).unwrap();
            assert!(image.pixels().any(|p| p[1] > 200 && p[0] < 165));
        }
    }
}
