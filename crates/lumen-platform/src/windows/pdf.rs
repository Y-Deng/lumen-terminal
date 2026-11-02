//! Windows' built-in PDF rasterizer; called only by the disposable decoder process.
use crate::PdfPage;
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream},
};
pub fn render(bytes: &[u8], page: u32) -> Result<PdfPage, String> {
    fn run(bytes: &[u8], page: u32) -> windows::core::Result<PdfPage> {
        unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            )?;
        }
        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                unsafe {
                    windows::Win32::System::WinRT::RoUninitialize();
                }
            }
        }
        let _apartment = Apartment;
        let input = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&input)?;
        writer.WriteBytes(bytes)?;
        writer.StoreAsync()?.join()?;
        writer.DetachStream()?;
        input.Seek(0)?;
        let doc = PdfDocument::LoadFromStreamAsync(&input)?.join()?;
        let count = doc.PageCount()?;
        if page == 0 || page > count {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80070057u32 as i32),
                "PDF page out of range",
            ));
        }
        let selected = doc.GetPage(page - 1)?;
        let size = selected.Size()?;
        if !size.Width.is_finite()
            || !size.Height.is_finite()
            || size.Width <= 0.
            || size.Height <= 0.
        {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80070057u32 as i32),
                "Invalid PDF page size",
            ));
        }
        let scale = 2048. / size.Width.max(size.Height).max(1.);
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth((size.Width * scale).round().clamp(1., 2048.) as u32)?;
        options.SetDestinationHeight((size.Height * scale).round().clamp(1., 2048.) as u32)?;
        let output = InMemoryRandomAccessStream::new()?;
        selected
            .RenderWithOptionsToStreamAsync(&output, &options)?
            .join()?;
        let length = output.Size()?;
        if length > 32 * 1024 * 1024 {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x8007000Eu32 as i32),
                "PDF raster limit",
            ));
        }
        output.Seek(0)?;
        let reader = DataReader::CreateDataReader(&output)?;
        reader.LoadAsync(length as u32)?.join()?;
        let mut encoded = vec![0; length as usize];
        reader.ReadBytes(&mut encoded)?;
        let rgba = image::load_from_memory(&encoded)
            .map_err(|e| {
                windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    e.to_string(),
                )
            })?
            .into_rgba8();
        selected.Close()?;
        Ok(PdfPage {
            rgba,
            source_size: (size.Width as u32, size.Height as u32),
            page,
            pages: count,
        })
    }
    run(bytes, page).map_err(|e| format!("PDF preview: {e}"))
}
