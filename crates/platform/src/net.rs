//! Connection, Wi-Fi networks, Bluetooth.
use crate::Post;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Foundation::TypedEventHandler;
use windows::Networking::Connectivity::*;
use windows::Win32::Devices::Bluetooth::{BluetoothFindFirstRadio, BluetoothFindNextRadio, BluetoothFindRadioClose, BLUETOOTH_FIND_RADIO_PARAMS};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wifi {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
    /// What Windows calls it; not always the name of the network.
    pub profile: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bluetooth {
    /// Twelve small hex digits.
    pub address: String,
    /// Sound goes through it, so it can be connected from here. Everything else connects by itself when it is used.
    pub audio: bool,
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
}
/// A device nearby that is not paired yet.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Found {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pairing {
    pub id: String,
    /// The code to compare or to type on the device; empty if there is none.
    pub pin: String,
    /// Somebody has to say whether the device shows the same code.
    pub ask: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub online: bool,
    /// Name of the connection; the network's name on Wi-Fi.
    pub name: String,
    pub wireless: bool,
    /// 0–4.
    pub bars: u8,
    /// `None`: this computer has no such radio.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub networks: Vec<Wifi>,
    /// Windows wants the location permission before it lists networks.
    pub blocked: bool,
    /// The network that could not be joined last time.
    pub failed: Option<String>,
    pub devices: Vec<Bluetooth>,
    /// The device that is being connected (`true`) or disconnected.
    pub linking: Option<(String, bool)>,
    /// The device that could not be connected last time.
    pub refused: Option<String>,
    /// Looking for new devices.
    pub finding: bool,
    pub found: Vec<Found>,
    pub pairing: Option<Pairing>,
    /// The new device that could not be paired last time.
    pub unpaired: Option<String>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    /// Look around for networks and devices.
    Scan,
    WifiPower(bool),
    BluetoothPower(bool),
    Connect(String, Option<String>),
    /// See whether joining this network has worked; so many looks are left.
    Check(String, u8),
    Disconnect,
    /// Connect or disconnect the Bluetooth device with this address.
    Link(String, bool),
    /// See whether that has worked; so many looks are left.
    Linked(String, bool, u8),
    /// Look for new devices, or forget those that were found.
    Find(bool),
    /// Something new is in the list of this search.
    Found,
    /// This search has taken long enough.
    FindEnd(u32),
    Pair(String),
    /// The code of the pairing, and whether it needs an answer.
    Pin(String, bool),
    Answer(bool),
    Paired(String, bool),
}

fn radio(kind: RadioKind) -> Option<Radio> {
    Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind))
}
fn power(kind: RadioKind, on: bool) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    if let Some(r) = radio(kind) {
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
    }
}

fn status(n: &mut Net) {
    (n.online, n.name, n.wireless, n.bars) = (false, String::new(), false, 0);
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return };
    n.online = p.GetNetworkConnectivityLevel().is_ok_and(|l| l == NetworkConnectivityLevel::InternetAccess);
    n.wireless = p.IsWlanConnectionProfile().unwrap_or(false);
    n.name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
    n.bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4).min(4);
}

struct Wlan {
    handle: HANDLE,
    interface: GUID,
}
impl Wlan {
    fn open() -> Option<Wlan> {
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut l = std::ptr::null_mut();
            let mut w = Wlan { handle: h, interface: GUID::zeroed() };
            if WlanEnumInterfaces(h, None, &mut l) != 0 || l.is_null() {
                return None;
            }
            let found = (*l).dwNumberOfItems > 0;
            if found {
                w.interface = (*l).InterfaceInfo[0].InterfaceGuid;
            }
            WlanFreeMemory(l as _);
            found.then_some(w)
        }
    }
    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(self.handle, &self.interface, 0, None, &mut l);
            if r != 0 || l.is_null() {
                return Err(r);
            }
            let mut out: Vec<Wifi> = vec![];
            for n in std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) {
                let s = &n.dot11Ssid;
                let ssid = String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let w = Wifi {
                    ssid,
                    signal: n.wlanSignalQuality,
                    secure: n.bSecurityEnabled.as_bool(),
                    known: n.dwFlags & 2 != 0,
                    connected: n.dwFlags & 1 != 0,
                    profile: crate::util::text(&n.strProfileName),
                };
                match out.iter_mut().find(|o| o.ssid == w.ssid) {
                    Some(o) => {
                        o.signal = o.signal.max(w.signal);
                        o.known |= w.known;
                        // Two different ones can have the same name. Better to ask for a password in vain.
                        o.secure |= w.secure;
                        if o.profile.is_empty() {
                            o.profile = w.profile;
                        }
                        o.connected |= w.connected;
                    }
                    None => out.push(w),
                }
            }
            WlanFreeMemory(l as _);
            out.sort_by_key(|w| (!w.connected, !w.known, std::cmp::Reverse(w.signal)));
            Ok(out)
        }
    }
    /// `true` when a new password is being tried.
    fn connect(&self, ssid: &str, password: Option<&str>) -> bool {
        let list = self.list().unwrap_or_default();
        // Gone since the list was shown.
        let Some(w) = list.iter().find(|w| w.ssid == ssid) else { return false };
        let save = |xml: String, replace: bool| unsafe {
            let mut why = 0;
            WlanSetProfile(self.handle, &self.interface, 0, &HSTRING::from(xml), None, replace, None, &mut why);
        };
        let name = match password {
            Some(p) => {
                save(profile(ssid, p), true);
                ssid
            }
            None if w.known => &w.profile,
            None if !w.secure => {
                save(profile(ssid, ""), false);
                ssid
            }
            None => return false,
        };
        let name = HSTRING::from(name);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        unsafe { WlanConnect(self.handle, &self.interface, &c, None) };
        password.is_some()
    }
    fn forget(&self, profile: &str) {
        unsafe {
            WlanDeleteProfile(self.handle, &self.interface, &HSTRING::from(profile), None);
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, None);
        }
    }
}
fn profile(ssid: &str, password: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let security = if password.is_empty() {
        "<authEncryption><authentication>open</authentication><encryption>none</encryption><useOneX>false</useOneX></authEncryption>".to_string()
    } else {
        format!("<authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption><sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", esc(password))
    };
    // Anybody can put up an open network with the same name, so those are never joined unasked.
    let mode = if password.is_empty() { "manual" } else { "auto" };
    let s = esc(ssid);
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{s}</name><SSIDConfig><SSID><name>{s}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security>{security}</security></MSM></WLANProfile>")
}

/// The address at the end of `Bluetooth#Bluetooth<this computer>-<device>`.
fn address(id: &str) -> String {
    id.rsplit('-').next().unwrap_or_default().chars().filter(char::is_ascii_hexdigit).collect::<String>().to_lowercase()
}
/// Is this sound filter that of the device?
fn belongs(filter: &str, address: &str) -> bool {
    let f = filter.to_lowercase();
    address.len() == 12 && (f.contains("bthenum") || f.contains("bthhfenum")) && f.contains(address)
}
/// The sound filters of all drivers, by their paths.
fn filters() -> Vec<String> {
    const AUDIO: GUID = GUID::from_u128(0x6994ad04_93ef_11d0_a3cc_00a0c9223196);
    unsafe {
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &AUDIO, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        let mut all = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&AUDIO, PCWSTR::null(), &mut all, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        all.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
/// Windows has no call to connect a paired device, but the driver of Bluetooth sound takes such a request
/// (`KSPROPERTY_ONESHOT_RECONNECT`, `KSPROPERTY_ONESHOT_DISCONNECT`). It can take seconds. `false`: nobody took it.
fn link(address: &str, on: bool) -> bool {
    #[repr(C)]
    struct Property {
        set: GUID,
        id: u32,
        flags: u32,
    }
    const BT_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    const KS_PROPERTY: u32 = 0x002F_0003;
    const GET: u32 = 1;
    let ask = Property { set: BT_AUDIO, id: if on { 0 } else { 1 }, flags: GET };
    let mut taken = false;
    for path in filters().iter().filter(|f| belongs(f, address)) {
        unsafe {
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
            let Ok(h) = CreateFileW(&HSTRING::from(path.as_str()), (GENERIC_READ | GENERIC_WRITE).0, share, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None) else { continue };
            let mut n = 0;
            taken |= DeviceIoControl(h, KS_PROPERTY, Some(&ask as *const Property as _), size_of::<Property>() as u32, None, 0, Some(&mut n), None).is_ok();
            let _ = CloseHandle(h);
        }
    }
    if !on {
        // That only moved the sound elsewhere; the device itself is still there.
        std::thread::sleep(Duration::from_millis(500));
        taken |= hang_up(address);
    }
    taken
}
/// End the connection with a device, whatever it is used for (`IOCTL_BTH_DISCONNECT_DEVICE`).
fn hang_up(address: &str) -> bool {
    const DISCONNECT: u32 = 0x0041_000C;
    let Ok(device) = u64::from_str_radix(address, 16) else { return false };
    let mut done = false;
    unsafe {
        let ask = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
        let mut radio = HANDLE::default();
        let Ok(find) = BluetoothFindFirstRadio(&ask, &mut radio) else { return false };
        loop {
            let mut n = 0;
            done |= DeviceIoControl(radio, DISCONNECT, Some(&device as *const u64 as _), 8, None, 0, Some(&mut n), None).is_ok();
            let _ = CloseHandle(radio);
            if BluetoothFindNextRadio(find, &mut radio).is_err() {
                break;
            }
        }
        let _ = BluetoothFindRadioClose(find);
    }
    done
}

/// A search for devices that are not paired. It ends when this is dropped.
struct Finder {
    watchers: Vec<DeviceWatcher>,
    seen: Arc<Mutex<Vec<DeviceInformation>>>,
}
impl Finder {
    fn new(tx: &Sender<Cmd>) -> Finder {
        let seen = Arc::new(Mutex::new(vec![]));
        let watch = |selector: Result<HSTRING>| -> Result<DeviceWatcher> {
            let w = DeviceInformation::CreateWatcherAqsFilter(&selector?)?;
            let (list, tell) = (seen.clone(), tx.clone());
            w.Added(&TypedEventHandler::new(move |_, d: Ref<DeviceInformation>| {
                list.lock().unwrap().push(d.ok()?.clone());
                let _ = tell.send(Cmd::Found);
                Ok(())
            }))?;
            // Many say their name only later.
            let (list, tell) = (seen.clone(), tx.clone());
            w.Updated(&TypedEventHandler::new(move |_, u: Ref<DeviceInformationUpdate>| {
                let (u, id) = (u.ok()?, u.ok()?.Id()?);
                let list = list.lock().unwrap();
                if let Some(d) = list.iter().find(|d| d.Id().is_ok_and(|i| i == id)) {
                    let was = d.Name()?;
                    d.Update(u)?;
                    if d.Name()? != was {
                        let _ = tell.send(Cmd::Found);
                    }
                }
                Ok(())
            }))?;
            w.Start()?;
            Ok(w)
        };
        let watchers = [BluetoothDevice::GetDeviceSelectorFromPairingState(false), BluetoothLEDevice::GetDeviceSelectorFromPairingState(false)].into_iter().filter_map(|s| watch(s).ok()).collect();
        Finder { watchers, seen }
    }
    fn found(&self) -> Vec<Found> {
        let all = self.seen.lock().unwrap();
        all.iter().filter_map(|d| Some(Found { id: d.Id().ok()?.to_string(), name: d.Name().ok()?.to_string() })).collect()
    }
    fn device(&self, id: &str) -> Option<DeviceInformation> {
        self.seen.lock().unwrap().iter().find(|d| d.Id().is_ok_and(|i| i == id)).cloned()
    }
}
impl Drop for Finder {
    fn drop(&mut self) {
        for w in &self.watchers {
            let _ = w.Stop();
        }
    }
}
/// Add what is new at the end, so nothing moves away from under the pointer. Devices without a name are left out,
/// and one that is there both as a classic and as a low energy device is listed once.
fn add_found(to: &mut Vec<Found>, all: Vec<Found>) {
    for f in all {
        if !f.name.trim().is_empty() && !to.iter().any(|t| address(&t.id) == address(&f.id)) {
            to.push(f);
        }
    }
}
/// Pair with a device; waits until that is done. Nobody is asked about a device that has no code to compare: it was
/// chosen from the list a moment ago.
fn pair(d: &DeviceInformation, tx: Sender<Cmd>, answer: Receiver<bool>) -> Result<bool> {
    let custom = d.Pairing()?.Custom()?;
    custom.PairingRequested(&TypedEventHandler::new(move |_, e: Ref<DevicePairingRequestedEventArgs>| {
        let e = e.ok()?;
        let hold = e.GetDeferral()?;
        match e.PairingKind()? {
            DevicePairingKinds::ConfirmOnly => e.Accept()?,
            DevicePairingKinds::DisplayPin => {
                let _ = tx.send(Cmd::Pin(e.Pin()?.to_string(), false));
                e.Accept()?;
            }
            DevicePairingKinds::ConfirmPinMatch => {
                let _ = tx.send(Cmd::Pin(e.Pin()?.to_string(), true));
                if answer.recv_timeout(Duration::from_secs(25)) == Ok(true) {
                    e.Accept()?;
                }
            }
            _ => {}
        }
        hold.Complete()
    }))?;
    let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::DisplayPin | DevicePairingKinds::ConfirmPinMatch;
    let status = custom.PairAsync(kinds)?.join()?.Status()?;
    Ok(status == DevicePairingResultStatus::Paired || status == DevicePairingResultStatus::AlreadyPaired)
}

fn paired() -> Vec<Bluetooth> {
    const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let ask = |selector: Result<HSTRING>| -> Result<Vec<Bluetooth>> {
        let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone()].into();
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &props)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let on = d.Properties().ok()?.Lookup(CONNECTED).ok().and_then(|v| v.cast::<windows::Foundation::IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
                Some(Bluetooth { address: address(&d.Id().ok()?.to_string()), audio: false, name: d.Name().ok()?.to_string(), connected: on, battery: None })
            })
            .collect())
    };
    let mut out = ask(BluetoothDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default();
    for d in ask(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        match out.iter_mut().find(|o| o.name == d.name) {
            Some(o) => o.connected |= d.connected,
            None => out.push(d),
        }
    }
    let sound = filters();
    for d in &mut out {
        d.audio = sound.iter().any(|f| belongs(f, &d.address));
    }
    // Battery levels hang on a driver-level device with a similar name.
    if out.iter().any(|d| d.connected) {
        let levels = || -> Result<Vec<(String, u8)>> {
            let props: windows_collections::IIterable<HSTRING> = vec![BATTERY.clone()].into();
            let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!("System.Devices.DeviceInstanceId:~<\"BTH\""), &props, DeviceInformationKind::Device)?.join()?;
            Ok(all
                .into_iter()
                .filter_map(|d| {
                    let v = d.Properties().ok()?.Lookup(BATTERY).ok()?.cast::<windows::Foundation::IReference<u8>>().ok()?.Value().ok()?;
                    Some((d.Name().ok()?.to_string(), v))
                })
                .collect())
        };
        for (name, v) in levels().unwrap_or_default() {
            if let Some(d) = out.iter_mut().find(|d| d.connected && name.starts_with(&d.name)) {
                d.battery = Some(v.min(100));
            }
        }
    }
    out.retain(|d| !d.name.is_empty());
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

pub fn start(post: Post<Net>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("network", move || {
        let send = own.clone();
        let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
            let _ = send.send(Cmd::Refresh);
            Ok(())
        }));
        for kind in [RadioKind::WiFi, RadioKind::Bluetooth] {
            if let Some(r) = radio(kind) {
                let send = own.clone();
                let _ = r.StateChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                    let _ = send.send(Cmd::Refresh);
                    Ok(())
                }));
                // Keep it: the event dies with the object.
                std::mem::forget(r);
            }
        }
        let mut net = Net::default();
        let mut last = None;
        let mut cmd = Cmd::Refresh;
        let mut finder: Option<Finder> = None;
        let mut search = 0;
        let mut reply: Option<Sender<bool>> = None;
        loop {
            let scan = matches!(cmd, Cmd::Scan);
            match cmd {
                Cmd::WifiPower(on) => power(RadioKind::WiFi, on),
                Cmd::BluetoothPower(on) => {
                    finder = None;
                    power(RadioKind::Bluetooth, on);
                }
                Cmd::Connect(ssid, pw) => {
                    net.failed = None;
                    if Wlan::open().is_some_and(|w| w.connect(&ssid, pw.as_deref())) {
                        later(&own, 1500, Cmd::Check(ssid, 10));
                    }
                    later(&own, 2500, Cmd::Scan);
                }
                Cmd::Check(ssid, left) => {
                    if let Some(w) = Wlan::open() {
                        let on = w.list().is_ok_and(|l| l.iter().any(|w| w.ssid == ssid && w.connected));
                        if on {
                            later(&own, 0, Cmd::Scan);
                        } else if left > 0 {
                            later(&own, 1500, Cmd::Check(ssid, left - 1));
                        } else {
                            // A wrong password must not stay, or nobody would be asked for the right one.
                            w.forget(&ssid);
                            net.failed = Some(ssid);
                            later(&own, 0, Cmd::Scan);
                        }
                    }
                }
                Cmd::Disconnect => unsafe {
                    if let Some(w) = Wlan::open() {
                        WlanDisconnect(w.handle, &w.interface, None);
                    }
                },
                Cmd::Link(address, on) if net.linking.is_none() => {
                    net.linking = Some((address.clone(), on));
                    net.refused = None;
                    let tx = own.clone();
                    crate::util::thread("bluetooth", move || {
                        let looks = if link(&address, on) { 10 } else { 0 };
                        let _ = tx.send(Cmd::Linked(address, on, looks));
                    });
                }
                Cmd::Linked(address, on, left) => {
                    net.devices = paired();
                    let done = net.devices.iter().any(|d| d.address == address && d.connected == on);
                    if done || left == 0 {
                        net.linking = None;
                        net.refused = (on && !done).then_some(address);
                    } else {
                        later(&own, 1000, Cmd::Linked(address, on, left - 1));
                    }
                }
                Cmd::Find(on) if net.pairing.is_none() => {
                    net.found.clear();
                    net.unpaired = None;
                    search += 1;
                    finder = on.then(|| Finder::new(&own));
                    if on {
                        later(&own, 40_000, Cmd::FindEnd(search));
                    }
                }
                Cmd::FindEnd(n) if n == search => finder = None,
                Cmd::Pair(id) if net.pairing.is_none() => {
                    net.unpaired = None;
                    // Looking around gets in the way of pairing, so that ends here; the list stays.
                    let known = finder.as_ref().and_then(|f| f.device(&id));
                    finder = None;
                    let (yes, answer) = channel();
                    reply = Some(yes);
                    net.pairing = Some(Pairing { id: id.clone(), ..Default::default() });
                    let tx = own.clone();
                    crate::util::thread("pairing", move || {
                        let device = known.map_or_else(|| DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id)).and_then(|a| a.join()), Ok);
                        let ok = device.and_then(|d| pair(&d, tx.clone(), answer)).unwrap_or(false);
                        let _ = tx.send(Cmd::Paired(id, ok));
                    });
                }
                Cmd::Pin(pin, ask) => {
                    if let Some(p) = &mut net.pairing {
                        (p.pin, p.ask) = (pin, ask);
                    }
                }
                Cmd::Answer(yes) => {
                    if let Some(r) = &reply {
                        let _ = r.send(yes);
                    }
                    if let Some(p) = &mut net.pairing {
                        (p.pin, p.ask) = (String::new(), false);
                    }
                }
                Cmd::Paired(id, ok) => {
                    (net.pairing, reply) = (None, None);
                    if ok {
                        net.found.retain(|f| f.id != id);
                        net.devices = paired();
                        // The connection follows a little later.
                        later(&own, 4000, Cmd::Scan);
                    } else {
                        net.unpaired = Some(id);
                    }
                }
                _ => {}
            }
            net.finding = finder.is_some();
            if let Some(f) = &finder {
                add_found(&mut net.found, f.found());
            }
            status(&mut net);
            let on = |k| radio(k).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
            (net.wifi, net.bluetooth) = (on(RadioKind::WiFi), on(RadioKind::Bluetooth));
            if scan {
                if let Some(w) = Wlan::open() {
                    unsafe { WlanScan(w.handle, &w.interface, None, None, None) };
                    match w.list() {
                        Ok(l) => (net.networks, net.blocked) = (l, false),
                        Err(e) => net.blocked = e == ERROR_ACCESS_DENIED.0,
                    }
                }
                net.devices = if net.bluetooth == Some(true) { paired() } else { vec![] };
            }
            if last.as_ref() != Some(&net) {
                last = Some(net.clone());
                post(net.clone());
            }
            cmd = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
        }
    });
    tx
}
fn later(tx: &Sender<Cmd>, ms: u64, c: Cmd) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(c);
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn new_devices_are_added_once_and_stay_in_place() {
        let f = |id: &str, name: &str| super::Found { id: id.into(), name: name.into() };
        let (z, a) = (f("Bluetooth#Bluetooth00:00:00:00:00:01-00:00:00:00:00:0a", "Zebra"), f("Bluetooth#Bluetooth00:00:00:00:00:01-00:00:00:00:00:0b", "Ant"));
        let low = f("BluetoothLE#BluetoothLE00:00:00:00:00:01-00:00:00:00:00:0a", "Zebra");
        let mut to = vec![];
        super::add_found(&mut to, vec![z.clone(), f("x-00:00:00:00:00:0c", "")]);
        super::add_found(&mut to, vec![a.clone(), z.clone(), low]);
        assert_eq!(to, [z, a]);
    }
    #[test]
    fn a_device_finds_its_own_sound_filters() {
        let a = super::address("Bluetooth#Bluetooth28:c5:d2:00:11:22-A1:b2:c3:d4:e5:f6");
        assert_eq!(a, "a1b2c3d4e5f6");
        let path = r"\?\BTHENUM#{0000110b-0000-1000-8000-00805f9b34fb}_LOCALMFG&0002#7&2a1b&0&A1B2C3D4E5F6_C00000000#{6994ad04}\sink";
        assert!(super::belongs(path, &a));
        assert!(!super::belongs(path, "001122334455"));
        assert!(!super::belongs(path, ""), "no address is nobody's");
        assert!(!super::belongs(r"\?\USB#VID_1234#A1B2C3D4E5F6#{6994ad04}\global", &a));
    }
    #[test]
    fn names_cannot_break_the_profile() {
        let p = super::profile("a<b>&\"c", "p&<w");
        assert!(p.contains("<name>a&lt;b&gt;&amp;&quot;c</name>") && p.contains("<keyMaterial>p&amp;&lt;w</keyMaterial>"));
        let open = super::profile("open", "");
        assert!(!open.contains("sharedKey") && open.contains(">manual<") && p.contains(">auto<"));
    }
}
