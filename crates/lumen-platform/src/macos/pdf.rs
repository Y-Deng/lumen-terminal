//! Quartz rasterization inside the disposable lumen-media worker.
use crate::PdfPage;
use objc2_core_foundation::{CFData, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGDataProvider, CGImageAlphaInfo,
    CGImageByteOrderInfo, CGPDFBox, CGPDFDocument, CGPDFPage,
};

pub fn render(bytes: &[u8], page: u32) -> Result<PdfPage, String> {
    let data = CFData::from_bytes(bytes);
    let provider = CGDataProvider::with_cf_data(Some(&data)).ok_or("Invalid PDF source")?;
    let doc = CGPDFDocument::with_provider(Some(&provider)).ok_or("Invalid PDF document")?;
    if !CGPDFDocument::is_unlocked(Some(&doc)) {
        return Err("PDF requires a password".into());
    }
    let pages = u32::try_from(CGPDFDocument::number_of_pages(Some(&doc)))
        .map_err(|_| "PDF page count exceeds limit")?;
    if page == 0 || page > pages {
        return Err("PDF page out of range".into());
    }
    let selected = CGPDFDocument::page(Some(&doc), page as usize).ok_or("PDF page unavailable")?;
    let bounds = CGPDFPage::box_rect(Some(&selected), CGPDFBox::CropBox);
    let (mut w, mut h) = (bounds.size.width, bounds.size.height);
    if ![w, h]
        .iter()
        .all(|n| n.is_finite() && *n > 0. && *n <= 1_000_000.)
    {
        return Err("Invalid PDF page dimensions".into());
    }
    if CGPDFPage::rotation_angle(Some(&selected)).rem_euclid(180) == 90 {
        std::mem::swap(&mut w, &mut h);
    }
    // PDF points are 1/72 inch. The terminal measures logical source pixels at 96 DPI.
    let source_size = (
        (w * 96. / 72.).round().max(1.) as u32,
        (h * 96. / 72.).round().max(1.) as u32,
    );
    let width = (w / w.max(h) * 2048.).round().max(1.) as u32;
    let height = (h / w.max(h) * 2048.).round().max(1.) as u32;
    let mut rgba = image::RgbaImage::from_pixel(width, height, image::Rgba([255; 4]));
    let rgb = CGColorSpace::new_device_rgb().ok_or("PDF color space unavailable")?;
    // SAFETY: the opaque white RGBA allocation has exactly height rows of this
    // stride. Only Quartz accesses its bytes until the context is dropped.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width as usize,
            height as usize,
            8,
            width as usize * 4,
            Some(&rgb),
            CGImageByteOrderInfo::Order32Big.0 | CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or("PDF bitmap allocation failed")?;
    // Quartz centers a page in a larger destination without enlarging it.
    // Map rotated page points to bitmap pixels explicitly; let Quartz handle
    // the crop-box origin and intrinsic page rotation in point coordinates.
    CGContext::scale_ctm(Some(&context), f64::from(width) / w, f64::from(height) / h);
    let page_rect = CGRect::new(CGPoint::ZERO, CGSize::new(w, h));
    let transform =
        CGPDFPage::drawing_transform(Some(&selected), CGPDFBox::CropBox, page_rect, 0, true);
    CGContext::concat_ctm(Some(&context), transform);
    CGContext::draw_pdf_page(Some(&context), Some(&selected));
    drop(context);
    Ok(PdfPage {
        rgba,
        source_size,
        page,
        pages,
    })
}
