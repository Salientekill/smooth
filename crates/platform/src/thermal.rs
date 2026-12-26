//! Read available temperature sensors without elevating Smooth.
use std::io::Read;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeSecurity, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOLE_AUTHENTICATION_CAPABILITIES, RPC_C_AUTHN_LEVEL_CALL, RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VARIANT, VT_I2, VT_I4, VT_INT, VT_R8, VT_UI2, VT_UI4};
use windows::Win32::System::Wmi::{IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY};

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
        if self.pdh.is_none() && self.pdh_checked.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(60)) {
            self.pdh_checked = Some(now);
            self.pdh = ThermalZone::open();
        }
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
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA || size > 1_048_576 {
                return None;
            }
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0
                || count as usize > buffer.len() * 8 / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return None;
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0 || i.FmtValue.CStatus == 1)
                .map(|i| (i.FmtValue.Anonymous.doubleValue - 273.15) as f32)
                .filter(|v| v.is_finite() && (1.0..=125.0).contains(v))
                .reduce(f32::max)
        }
    }
}

impl Drop for ThermalZone {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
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
