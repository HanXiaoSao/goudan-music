//! 封面解码：**WIC 流式缩放**（边解码边缩到 160px）+ 磁盘缩略图缓存。
//!
//! 原来的 `GdipLoadImageFromStream` 会把 1500px 原图整张解进内存（≈8.6MB），
//! 峰值直接击穿 10MB 预算。WIC 的 scaler 只读缩放所需的数据块，峰值 ≤0.5MB。
//! 运行期优先读磁盘缓存（160×160×4 = 100KB），首次生成后才走 WIC。
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::ptr;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use winapi::ctypes::c_void;
use winapi::shared::guiddef::GUID;
use winapi::shared::wtypesbase::CLSCTX_INPROC_SERVER;
use winapi::um::combaseapi::CoCreateInstance;
use winapi::um::libloaderapi::{GetProcAddress, LoadLibraryW};
use winapi::um::objbase::CoInitialize;
use winapi::um::objidlbase::IStream;
use winapi::um::unknwnbase::IUnknown;
use winapi::um::wincodec::{
    GUID_WICPixelFormat32bppBGRA, IWICBitmapClipper, IWICBitmapDecoder, IWICBitmapFrameDecode,
    IWICBitmapScaler, IWICFormatConverter, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand, WICRect,
};

use crate::render::gfx::{GdipCreateBitmapFromScan0, GdipDisposeImage};

/// 单张瓦片字节数：160px 封面 100KB。
fn tile_bytes(px: i32) -> usize { px as usize * px as usize * 4 }
/// 磁盘缓存上限：按**字节**算，不再用张数（1500 张 × 100KB 其实是 150MB，和文档承诺的 30MB 差 5 倍）。
const MAX_CACHE_BYTES: u64 = 50 * 1024 * 1024;

// CLSID_WICImagingFactory / IID_IWICImagingFactory，直接写常量避免依赖宏生成的符号
const CLSID_FACTORY: GUID = GUID {
    Data1: 0xcacaf262, Data2: 0x9370, Data3: 0x4615,
    Data4: [0xa1, 0x3b, 0x9f, 0x55, 0x39, 0xda, 0x4c, 0x0a],
};
const IID_FACTORY: GUID = GUID {
    Data1: 0xec5ec8a9, Data2: 0xc395, Data3: 0x4314,
    Data4: [0x9c, 0x77, 0x54, 0xd7, 0xa9, 0x35, 0xff, 0x70],
};

pub(crate) struct CoverJob {
    pub(crate) album: u64,
    pub(crate) path: String,
    pub(crate) offset: u64,
    pub(crate) len: u32,
    pub(crate) gen: u64,
    /// 目标边长：160 = 底栏/沉浸/专辑页，40 = 列表行
    pub(crate) px: i32,
}

pub(crate) struct CoverDone {
    pub(crate) album: u64,
    pub(crate) gen: u64,
    pub(crate) px: i32,
    pub(crate) pix: Vec<u8>,
    /// 任务出队时已经不在当前 want 集合里：跳过解码，UI 只清 pending 不记失败
    pub(crate) skipped: bool,
}

pub(crate) struct Cover {
    pub(crate) img: *mut c_void,
    /// GdipCreateBitmapFromScan0 borrows this buffer: it must outlive the image
    pub(crate) _pix: Vec<u8>,
    pub(crate) id: usize,
    /// 源图边长（160 / 40），绘制时按它换算源矩形
    pub(crate) px: i32,
}

impl Cover {
    pub(crate) unsafe fn new(pix: Vec<u8>, id: usize, px: i32) -> Option<Cover> {
        if pix.len() != tile_bytes(px) { return None; }
        let mut img: *mut c_void = ptr::null_mut();
        let hr = GdipCreateBitmapFromScan0(px, px, px * 4, 0x0026_200A,
            pix.as_ptr() as *mut u8, &mut img);
        if hr != 0 || img.is_null() { return None; }
        Some(Cover { img, _pix: pix, id, px })
    }

    /// 绘制封面并沿边缘盖一圈所在表面色的遮罩环，遮住缩放/圆角锯齿。
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn paint_on(&self, g: *mut c_void, x: f32, y: f32,
                                  size: f32, radius: f32, ring: u32) {
        if !self.img.is_null() {
            crate::render::gfx::draw_cover_on(g, self.img, self.px, x, y, size, radius, ring);
        }
    }

    pub(crate) unsafe fn dispose(&mut self) {
        if !self.img.is_null() {
            GdipDisposeImage(self.img);
            self.img = ptr::null_mut();
        }
    }
}

fn cache_dir() -> PathBuf { crate::config::Config::dir().join("thumbs") }

/// `fsize` 是这个音频文件的字节数：文件名不变但内容被替换时，
/// 只靠 (path, offset, len) 会一直命中旧缩略图，必须把文件版本带进 key。
fn cache_path(path: &str, offset: u64, len: u32, fsize: u64, mtime: u128, px: i32) -> PathBuf {
    let mut key = Vec::with_capacity(path.len() + 32);
    key.extend_from_slice(path.as_bytes());
    key.extend_from_slice(&offset.to_le_bytes());
    key.extend_from_slice(&len.to_le_bytes());
    key.extend_from_slice(&fsize.to_le_bytes());
    key.extend_from_slice(&mtime.to_le_bytes());
    key.extend_from_slice(&px.to_le_bytes());
    let mut h: u64 = 14695981039346656037;
    for b in key {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    cache_dir().join(format!("{:016x}.bin", h))
}

unsafe fn release<T>(p: *mut T) {
    if !p.is_null() { (*(p as *mut IUnknown)).Release(); }
}

/// 把已经解好的 WIC 帧裁中心正方形并缩放到 px×px 的 BGRA 缓冲。
unsafe fn wic_scale_frame(factory: *mut IWICImagingFactory,
                          frame: *mut IWICBitmapFrameDecode, px: i32) -> Option<Vec<u8>> {
    let mut scaler: *mut IWICBitmapScaler = ptr::null_mut();
    let mut converter: *mut IWICFormatConverter = ptr::null_mut();
    let mut clipper: *mut IWICBitmapClipper = ptr::null_mut();
    let bytes = tile_bytes(px);
    let mut out = vec![0u8; bytes];
    // 非正方形封面：先取中心最大正方形，再缩放到 px，避免被直接拉伸变形
    let mut fw: u32 = 0;
    let mut fh: u32 = 0;
    let sz_ok = (*frame).GetSize(&mut fw, &mut fh) == 0 && fw > 0 && fh > 0;
    let mut src: *const _ = frame as *const _;
    let mut has_clip = false;
    if sz_ok && fw != fh {
        let side = fw.min(fh);
        let rect = WICRect {
            X: ((fw - side) / 2) as i32,
            Y: ((fh - side) / 2) as i32,
            Width: side as i32,
            Height: side as i32,
        };
        if (*factory).CreateBitmapClipper(&mut clipper) == 0 && !clipper.is_null()
            && (*clipper).Initialize(frame as *const _, &rect) == 0 {
            src = clipper as *const _;
            has_clip = true;
        }
    }
    let ok = (*factory).CreateBitmapScaler(&mut scaler) == 0 && !scaler.is_null()
        && (*scaler).Initialize(src, px as u32, px as u32,
            WICBitmapInterpolationModeFant) == 0
        && (*factory).CreateFormatConverter(&mut converter) == 0 && !converter.is_null()
        && (*converter).Initialize(scaler as *const _, &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone, ptr::null(), 0.0, WICBitmapPaletteTypeMedianCut) == 0
        && (*converter).CopyPixels(ptr::null(), (px * 4) as u32,
            bytes as u32, out.as_mut_ptr()) == 0;
    release(converter);
    release(scaler);
    if has_clip { release(clipper); }
    if ok { Some(out) } else { None }
}

/// 动态取 `shlwapi!SHCreateMemStream`：把内存里的封面字节包成 IStream，
/// 不需要先写临时文件再让 WIC 打开（受限目录 / 只读环境里封面仍能显示）。
unsafe fn mem_stream_fn() -> Option<extern "system" fn(*const u8, u32) -> *mut c_void> {
    use std::sync::OnceLock;
    static ADDR: OnceLock<usize> = OnceLock::new();
    let addr = *ADDR.get_or_init(|| {
        let wide: Vec<u16> = "shlwapi.dll".encode_utf16().chain(std::iter::once(0)).collect();
        let h = LoadLibraryW(wide.as_ptr());
        if h.is_null() { return 0; }
        let p = GetProcAddress(h, c"SHCreateMemStream".as_ptr());
        p as usize
    });
    if addr == 0 { None } else {
        Some(std::mem::transmute::<usize, extern "system" fn(*const u8, u32) -> *mut c_void>(addr))
    }
}

/// 用 WIC 从内存字节解码并缩放到 px×px BGRA（全程不落盘）。
unsafe fn wic_tile_bytes(data: &[u8], px: i32) -> Option<Vec<u8>> {
    if data.is_empty() { return None; }
    let create_mem = mem_stream_fn()?;
    let mut factory: *mut IWICImagingFactory = ptr::null_mut();
    if CoCreateInstance(&CLSID_FACTORY, ptr::null_mut(), CLSCTX_INPROC_SERVER,
        &IID_FACTORY, &mut factory as *mut _ as *mut *mut c_void) != 0 || factory.is_null() {
        return None;
    }
    let stream = create_mem(data.as_ptr(), data.len().min(u32::MAX as usize) as u32);
    if stream.is_null() {
        release(factory);
        return None;
    }
    let mut decoder: *mut IWICBitmapDecoder = ptr::null_mut();
    let dec_ok = (*factory).CreateDecoderFromStream(
        stream as *const IStream, ptr::null(),
        WICDecodeMetadataCacheOnDemand, &mut decoder) == 0 && !decoder.is_null();
    if !dec_ok {
        release(stream as *mut IUnknown);
        release(factory);
        return None;
    }
    let mut frame: *mut IWICBitmapFrameDecode = ptr::null_mut();
    let file_ok = (*decoder).GetFrame(0, &mut frame) == 0 && !frame.is_null();
    let pix = if file_ok { wic_scale_frame(factory, frame, px) } else { None };
    release(frame);
    release(decoder);
    release(stream as *mut IUnknown);
    release(factory);
    pix
}

/// 解码内嵌封面：先查磁盘缓存；未命中就从音频文件读出内嵌图字节，
/// 用内存 IStream 交给 WIC 缩放解码（不落临时文件，缓存目录不可写也能显示）。
/// 磁盘缩略图写入是尽力而为：失败只影响下次启动速度，不影响本次显示。
pub(crate) fn decode_cover(path: &str, offset: u64, len: u32, px: i32) -> Option<Vec<u8>> {
    if len == 0 || len > 6_000_000 { return None; }
    let (fsize, mtime) = fs::metadata(path).map(|m| {
        let mt = m.modified().ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos()).unwrap_or(0);
        (m.len(), mt)
    }).unwrap_or((0, 0));
    let cache = cache_path(path, offset, len, fsize, mtime, px);
    if let Ok(pix) = fs::read(&cache) {
        if pix.len() == tile_bytes(px) { return Some(pix); }
    }

    // 只读内嵌图数据本身（通常 30–150KB，最大 6MB），不进临时文件
    let mut data = vec![0u8; len as usize];
    {
        let mut f = File::open(path).ok()?;
        f.seek(SeekFrom::Start(offset)).ok()?;
        f.read_exact(&mut data).ok()?;
    }
    let pix = unsafe { wic_tile_bytes(&data, px) }?;

    // 原子落盘：先写临时名再改名，避免读到半张图；任何写失败都直接忽略
    let dir = cache_dir();
    if fs::create_dir_all(&dir).is_ok() {
        if let Some(hash) = cache.file_name().map(|n| n.to_string_lossy().replace(".bin", "")) {
            let partial = dir.join(format!("{hash}.part"));
            if let Ok(mut w) = File::create(&partial) {
                if w.write_all(&pix).is_ok() {
                    drop(w);
                    if fs::rename(&partial, &cache).is_ok() {
                        // 新写入后就地执行容量裁剪，长会话不会无限增长。
                        trim_cache();
                    } else {
                        let _ = fs::remove_file(&partial);
                    }
                } else {
                    drop(w);
                    let _ = fs::remove_file(&partial);
                }
            }
        }
    }
    Some(pix)
}

/// 启动时惰性清理：按**字节总量**控制，超限从最旧的开始删；临时 `.src` / `.part` 一律清掉。
fn trim_cache() {
    let Ok(rd) = fs::read_dir(cache_dir()) else { return };
    let mut bins: Vec<(Option<std::time::SystemTime>, u64, PathBuf)> = Vec::new();
    let mut total: u64 = 0;
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if !name.ends_with(".bin") {
            // 临时源文件 / 半成品 / 旧版残留 `.src` 一律清掉
            let _ = fs::remove_file(&p);
        } else {
            let Ok(md) = e.metadata() else { continue };
            let sz = md.len();
            total += sz;
            bins.push((md.modified().ok(), sz, p));
        }
    }
    if total <= MAX_CACHE_BYTES { return; }
    bins.sort_by_key(|a| a.0);
    for (_, sz, p) in bins {
        if total <= MAX_CACHE_BYTES { break; }
        if fs::remove_file(&p).is_ok() { total = total.saturating_sub(sz); }
    }
}

/// 当前界面真正需要的封面 key 集合（由 UI 线程维护）。
/// 封面线程在出队时先查一次：滚动 / 换页后过时的任务直接跳过，
/// 不再把新可见行排在已经没人看的中转任务后面（快速滚动后封面一直不出来的根因）。
pub(crate) type WantedKeys = Arc<Mutex<HashSet<u64>>>;

pub(crate) fn cover_worker(rx: Receiver<CoverJob>, tx: Sender<CoverDone>, wanted: WantedKeys) {
    unsafe { CoInitialize(ptr::null_mut()); }
    trim_cache();
    while let Ok(job) = rx.recv() {
        let still_wanted = {
            let w = wanted.lock().unwrap_or_else(|e| e.into_inner());
            w.contains(&job.album)
        };
        if !still_wanted {
            // 清掉过时任务：UI 侧只需从 pending 里移除，不应把它当成坏文件；
            // 仍要通知一次重绘，UI 才能腾出并发位并派发当前 want 的新任务。
            let sent = tx.send(CoverDone {
                album: job.album, gen: job.gen, px: job.px,
                pix: Vec::new(), skipped: true,
            }).is_ok();
            crate::COVER_READY.store(true, std::sync::atomic::Ordering::Relaxed);
            if !sent { break; }
            continue;
        }
        let pix = decode_cover(&job.path, job.offset, job.len, job.px).unwrap_or_default();
        let sent = tx.send(CoverDone {
            album: job.album, gen: job.gen, px: job.px, pix, skipped: false,
        }).is_ok();
        crate::COVER_READY.store(true, std::sync::atomic::Ordering::Relaxed);
        if !sent { break; }
    }
}

#[cfg(test)]
mod tests {
    use super::cache_path;

    #[test]
    fn thumbnail_key_changes_when_same_size_file_is_replaced() {
        let a = cache_path("C:/m/a.flac", 10, 20, 1000, 111, 192);
        let b = cache_path("C:/m/a.flac", 10, 20, 1000, 222, 192);
        let c = cache_path("C:/m/a.flac", 10, 20, 1000, 111, 192);
        assert_ne!(a, b);
        assert_eq!(a, c);
    }
}
