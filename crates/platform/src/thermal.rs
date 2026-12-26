//! Read available temperature sensors without elevating Smooth.
use std::ffi::c_void;
use std::io::Read;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, BSTR, HSTRING};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeSecurity, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOLE_AUTHENTICATION_CAPABILITIES, RPC_C_AUTHN_LEVEL_CALL, RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Ioctl::{PropertyStandardQuery, StorageDeviceProperty, StorageDeviceTemperatureProperty, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VARIANT, VT_I2, VT_I4, VT_INT, VT_R8, VT_UI2, VT_UI4};
use windows::Win32::System::Wmi::{IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY};
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Cpu,
    WindowsZone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub celsius: f32,
    pub source: Source,
}

/// What a sensor belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Cpu,
    Graphics,
    Drive,
    /// Somewhere inside, and Windows does not say where.
    Zone,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sensor {
    pub part: Part,
    /// The model, or what Windows calls the zone.
    pub name: String,
    pub celsius: f32,
    /// More sensors of the same part.
    pub others: Vec<f32>,
    /// From when on it is too warm, and far too warm.
    pub limits: (f32, f32),
}
impl Sensor {
    fn new(part: Part, name: String, celsius: f32) -> Sensor {
        let limits = if part == Part::Drive { (70.0, 80.0) } else { (85.0, 95.0) };
        Sensor { part, name, celsius, others: vec![], limits }
    }
}

#[derive(Default)]
pub struct Reader {
    pdh: Option<ThermalZone>,
    pdh_checked: Option<Instant>,
    first: Option<f32>,
    varied: bool,
    wmi: Option<IWbemServices>,
    last: Option<Instant>,
    reading: Option<Reading>,
}

impl Reader {
    /// Prefer the same performance counter used by Notivago.
    pub fn sample(&mut self) -> Option<Reading> {
        let now = Instant::now();
        if let Some(celsius) = helper() {
            return Some(Reading { celsius, source: Source::Cpu });
        }
        self.open();
        if let Some(pdh) = &self.pdh {
            let celsius = self.accept(pdh.hottest_c())?;
            return Some(Reading { celsius, source: Source::WindowsZone });
        }
        // WMI is relatively expensive. Refresh at most every ten seconds.
        if self.last.is_some_and(|t| now.duration_since(t) < Duration::from_secs(10)) {
            return self.reading;
        }
        self.last = Some(now);
        let raw = (|| {
            if self.wmi.is_none() {
                self.wmi = connect();
            }
            zone(self.wmi.as_ref()?)
        })();
        self.reading = self.accept(raw).map(|celsius| Reading { celsius, source: Source::WindowsZone });
        self.reading
    }

    fn open(&mut self) {
        let now = Instant::now();
        if self.pdh.is_none() && self.pdh_checked.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(60)) {
            self.pdh_checked = Some(now);
            self.pdh = ThermalZone::open();
        }
    }
    /// Everything that tells its temperature to a program without special rights. Only for a list somebody looks at:
    /// asking may keep a graphics card or a drive awake.
    pub fn all(&mut self) -> Vec<Sensor> {
        self.open();
        let cpu = helper().map(|c| Sensor::new(Part::Cpu, String::new(), c));
        let zones = self.pdh.as_ref().map(ThermalZone::all).unwrap_or_default();
        let zones = zones.into_iter().map(|(name, c)| Sensor::new(Part::Zone, name.rsplit('.').next().unwrap_or("").into(), c));
        cpu.into_iter().chain(graphics()).chain((0..16).filter_map(drive)).chain(zones).collect()
    }

    fn accept(&mut self, raw: Option<f32>) -> Option<f32> {
        let value = raw.filter(|v| v.is_finite() && (1.0..=125.0).contains(v))?;
        let first = *self.first.get_or_insert(value);
        self.varied |= (value - first).abs() >= 0.5;
        self.varied.then_some(value)
    }
}

/// Windows thermal zones are approximate and may be permanently fixed.
struct ThermalZone {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl ThermalZone {
    fn open() -> Option<Self> {
        unsafe {
            let mut zone = Self { query: Default::default(), counter: Default::default() };
            if PdhOpenQueryW(None, 0, &mut zone.query) != 0 {
                std::mem::forget(zone);
                return None;
            }
            (PdhAddEnglishCounterW(zone.query, w!("\\Thermal Zone Information(*)\\Temperature"), 0, &mut zone.counter) == 0).then_some(zone)
        }
    }

    fn hottest_c(&self) -> Option<f32> {
        self.all().into_iter().map(|z| z.1).reduce(f32::max)
    }
    /// All zones by name. Empty when they cannot be read.
    fn all(&self) -> Vec<(String, f32)> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return vec![];
            }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA || size > 1_048_576 {
                return vec![];
            }
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0
                || count as usize > buffer.len() * 8 / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return vec![];
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0 || i.FmtValue.CStatus == 1)
                .map(|i| (i.szName.to_string().unwrap_or_default(), (i.FmtValue.Anonymous.doubleValue - 273.15) as f32))
                .filter(|z| z.1.is_finite() && (1.0..=125.0).contains(&z.1))
                .collect()
        }
    }
}

impl Drop for ThermalZone {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// The graphics cards, asked as Task Manager does it. The headers of `windows` that have this are for drivers.
fn graphics() -> Vec<Sensor> {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Adapter {
        handle: u32,
        luid: [u32; 2],
        sources: u32,
        precise: i32,
    }
    #[repr(C)]
    struct List {
        count: u32,
        adapters: *mut Adapter,
    }
    #[repr(C)]
    struct Query {
        adapter: u32,
        kind: i32,
        data: *mut c_void,
        size: u32,
    }
    /// `D3DKMT_ADAPTER_PERFDATA`
    #[repr(C)]
    #[derive(Default)]
    struct Performance {
        index: u32,
        clocks_and_bandwidths: [u64; 5],
        fan: u32,
        power: u32,
        /// In tenths of a degree, 0 if it does not say.
        temperature: u32,
        state: u8,
    }
    const NAMES: i32 = 8;
    const PERFORMANCE: i32 = 62;
    windows_core::link!("gdi32.dll" "system" fn D3DKMTEnumAdapters2(list: *mut List) -> i32);
    windows_core::link!("gdi32.dll" "system" fn D3DKMTQueryAdapterInfo(query: *mut Query) -> i32);
    windows_core::link!("gdi32.dll" "system" fn D3DKMTCloseAdapter(adapter: *const u32) -> i32);
    unsafe {
        let mut list = List { count: 0, adapters: std::ptr::null_mut() };
        if D3DKMTEnumAdapters2(&mut list) != 0 {
            return vec![];
        }
        // One may be plugged in between the two calls.
        let mut all = vec![Adapter::default(); list.count as usize + 4];
        list = List { count: all.len() as u32, adapters: all.as_mut_ptr() };
        if D3DKMTEnumAdapters2(&mut list) != 0 {
            return vec![];
        }
        all.truncate(list.count as usize);
        let mut out = vec![];
        for a in all {
            let mut p = Performance::default();
            let ask = |kind, data: *mut c_void, size: usize| D3DKMTQueryAdapterInfo(&mut Query { adapter: a.handle, kind, data, size: size as u32 }) == 0;
            if ask(PERFORMANCE, &mut p as *mut _ as _, size_of::<Performance>()) && (10..=1500).contains(&p.temperature) {
                // Four texts of the same length; the first is the name.
                let mut names = [0u16; 4 * 260];
                ask(NAMES, names.as_mut_ptr() as _, size_of_val(&names));
                out.push(Sensor::new(Part::Graphics, card(&crate::util::text(&names[..260])), p.temperature as f32 / 10.0));
            }
            D3DKMTCloseAdapter(&a.handle);
        }
        out
    }
}

/// The name of a card without what says nothing: `Intel(R) UHD Graphics`, `… Laptop GPU`.
fn card(name: &str) -> String {
    let name = name.replace("(R)", "").replace("(TM)", "");
    name.trim().trim_end_matches(" GPU").to_string()
}

/// A drive by its number. Needs no rights, because it is opened for nothing but questions.
fn drive(n: u32) -> Option<Sensor> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(format!(r"\\.\PhysicalDrive{n}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let ask = |id| {
            let q = STORAGE_PROPERTY_QUERY { PropertyId: id, QueryType: PropertyStandardQuery, ..Default::default() };
            let (mut b, mut len) = (vec![0u8; 1024], 0);
            DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(b.as_mut_ptr() as _), b.len() as u32, Some(&mut len), None).ok()?;
            b.truncate(len as usize);
            Some(b)
        };
        let heat = ask(StorageDeviceTemperatureProperty);
        let about = heat.as_ref().and_then(|_| ask(StorageDeviceProperty));
        let _ = CloseHandle(h);
        drive_heat(&heat?, &about.map(|b| model(&b)).unwrap_or_default())
    }
}
/// `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`: the limits, how many sensors there are, and then those.
fn drive_heat(b: &[u8], name: &str) -> Option<Sensor> {
    let at = |i: usize| Some(i16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]) as f32);
    let real = |c: &f32| (1.0..=125.0).contains(c);
    // The first one stands for the whole drive.
    let mut all = (0..at(12)?.clamp(0.0, 16.0) as usize).filter_map(|i| at(24 + i * 16 + 2)).filter(real);
    let mut s = Sensor::new(Part::Drive, name.into(), all.next()?);
    s.others = all.collect();
    if let (Some(far), Some(warm)) = (at(8).filter(real), at(10).filter(real)) {
        if warm <= far {
            s.limits = (warm, far);
        }
    }
    Some(s)
}
/// The name in a `STORAGE_DEVICE_DESCRIPTOR`.
fn model(b: &[u8]) -> String {
    let from = b.get(16..20).map_or(0, |o| u32::from_le_bytes([o[0], o[1], o[2], o[3]]) as usize);
    let text = b.get(from..).filter(|_| from > 0).unwrap_or_default();
    String::from_utf8_lossy(text.split(|c| *c == 0).next().unwrap_or_default()).trim().into()
}

/// An optional machine-specific helper can supply a genuine CPU sensor.
fn helper() -> Option<f32> {
    let file = std::fs::File::open(crate::util::data_dir().join("cpu-temp.txt")).ok()?;
    let mut text = String::new();
    file.take(129).read_to_string(&mut text).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_millis();
    parse_helper(&text, now)
}

fn parse_helper(text: &str, now: u128) -> Option<f32> {
    if text.len() > 128 {
        return None;
    }
    let temp = text.lines().find_map(|s| s.strip_prefix("cpu_temp=")?.parse::<f32>().ok())?;
    let at = text.lines().find_map(|s| s.strip_prefix("unix_ms=")?.parse::<u128>().ok())?;
    (now.abs_diff(at) <= 5000 && temp.is_finite() && (1.0..125.0).contains(&temp)).then_some(temp)
}

fn connect() -> Option<IWbemServices> {
    unsafe {
        let _ = CoInitializeSecurity(None, -1, None, None, RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOLE_AUTHENTICATION_CAPABILITIES(0), None);
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let service = locator.ConnectServer(&BSTR::from("ROOT\\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
        CoSetProxyBlanket(&service, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOLE_AUTHENTICATION_CAPABILITIES(0)).ok()?;
        Some(service)
    }
}

fn zone(service: &IWbemServices) -> Option<f32> {
    unsafe {
        let query =
            service.ExecQuery(&BSTR::from("WQL"), &BSTR::from("SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature"), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
        let mut highest: Option<f32> = None;
        for _ in 0..16 {
            let mut item = [None];
            let mut got = 0;
            if query.Next(250, &mut item, &mut got).is_err() || got == 0 {
                break;
            }
            let Some(obj) = &item[0] else { continue };
            let mut value = VARIANT::default();
            if obj.Get(w!("CurrentTemperature"), 0, &mut value, None, None).is_err() {
                continue;
            }
            let v = &value.Anonymous.Anonymous;
            let raw = match v.vt {
                VT_I2 => v.Anonymous.iVal as f64,
                VT_UI2 => v.Anonymous.uiVal as f64,
                VT_I4 | VT_INT => v.Anonymous.lVal as f64,
                VT_UI4 => v.Anonymous.ulVal as f64,
                VT_R8 => v.Anonymous.dblVal,
                _ => continue,
            };
            let c = (raw / 10.0 - 273.15) as f32;
            if c.is_finite() && (1.0..125.0).contains(&c) {
                highest = Some(highest.map_or(c, |old| old.max(c)));
            }
        }
        highest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As an NVMe drive answered: 40 °C, two more sensors, warm from 86 and far too warm from 93.
    #[test]
    fn names_of_cards_are_short() {
        assert_eq!(card("NVIDIA GeForce RTX 4050 Laptop GPU"), "NVIDIA GeForce RTX 4050 Laptop");
        assert_eq!(card("Intel(R) UHD Graphics "), "Intel UHD Graphics");
    }
    #[test]
    fn reads_the_answer_of_a_drive() {
        let head: [i16; 12] = [40, 0, 72, 0, 93, 86, 3, 0, 0, 0, 0, 0];
        let one = |i: i16, c: i16| [i, c, 86, -32768, 257, 1, 0, 0];
        let b: Vec<u8> = head.into_iter().chain(one(0, 40)).chain(one(1, 41)).chain(one(2, 44)).flat_map(i16::to_le_bytes).collect();
        let s = drive_heat(&b, "SSD").unwrap();
        assert_eq!((s.celsius, s.others.as_slice(), s.limits), (40.0, &[41.0, 44.0][..], (86.0, 93.0)));
        // Cut off, without sensors, or without a value.
        assert!(drive_heat(&b[..20], "").is_none() && drive_heat(&[], "").is_none());
        let none: Vec<u8> = head.into_iter().chain(one(0, 0)).flat_map(i16::to_le_bytes).collect();
        assert!(drive_heat(&none, "").is_none());
    }
    #[test]
    fn reads_the_name_of_a_drive() {
        let mut b = vec![0u8; 24];
        assert_eq!(model(&b), "");
        b[16] = 24;
        b.extend(b"  Fast SSD 1  \0more");
        assert_eq!(model(&b), "Fast SSD 1");
        b[17] = 200;
        assert_eq!(model(&b), "");
        assert_eq!(model(&[1, 2]), "");
    }
    #[test]
    fn fixed_or_invalid_zones_are_not_trusted() {
        let mut reader = Reader::default();
        assert_eq!(reader.accept(Some(50.0)), None);
        assert_eq!(reader.accept(Some(50.0)), None);
        assert_eq!(reader.accept(Some(f32::NAN)), None);
        assert_eq!(reader.accept(Some(51.0)), Some(51.0));
        assert_eq!(reader.accept(Some(50.0)), Some(50.0));
        assert_eq!(reader.accept(None), None);
    }

    #[test]
    fn helper_rejects_stale_invalid_and_out_of_range_readings() {
        assert_eq!(parse_helper("cpu_temp=52.5\nunix_ms=10000", 12000), Some(52.5));
        for text in ["cpu_temp=NaN\nunix_ms=10000", "cpu_temp=125\nunix_ms=10000", "cpu_temp=0\nunix_ms=10000", "cpu_temp=52", "cpu_temp=52\nunix_ms=1"] {
            assert_eq!(parse_helper(text, 10000), None);
        }
        assert_eq!(parse_helper("cpu_temp=52\nunix_ms=16000", 10000), None);
    }
}
