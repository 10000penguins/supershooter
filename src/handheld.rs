//! RG40XX H on Anbernic's stock firmware: draws straight to the Linux
//! framebuffer and reads the kernel joystick device.

use crate::canvas::{Canvas, HEIGHT, WIDTH};
use crate::platform::Controls;
use std::fs::File;
use std::io::{Error, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

pub struct Platform {
    screen: Screen,
    pad: Pad,
}

impl Platform {
    pub fn new() -> Result<Self, String> {
        // Pad first: without it the player could not quit.
        Ok(Platform { pad: Pad::open()?, screen: Screen::open()? })
    }

    pub fn controls(&mut self) -> Controls {
        self.pad.read()
    }

    pub fn present(&mut self, canvas: &Canvas) -> Result<(), String> {
        self.screen.present(canvas);
        Ok(())
    }
}

/// ioctl with a pointer argument.
///
/// # Safety
/// `arg` must be the type that `request` expects.
unsafe fn ioctl<T>(file: &File, request: u32, arg: &mut T) -> Result<(), Error> {
    // The type of `request` differs between C libraries.
    match unsafe { libc::ioctl(file.as_raw_fd(), request as _, arg as *mut T) } {
        -1 => Err(Error::last_os_error()),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------- screen

const FBIOGET_VSCREENINFO: u32 = 0x4600;
const FBIOGET_FSCREENINFO: u32 = 0x4602;
const FBIOPAN_DISPLAY: u32 = 0x4606;
const FBIO_WAITFORVSYNC: u32 = 0x4004_4620;

/// `struct fb_bitfield`
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Channel {
    offset: u32,
    length: u32,
    msb_right: u32,
}

impl Channel {
    fn pack(self, value: u32) -> u32 {
        (value >> (8 - self.length.min(8))) << self.offset
    }
}

/// `struct fb_var_screeninfo`
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VarInfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: Channel,
    green: Channel,
    blue: Channel,
    alpha: Channel,
    rest: [u32; 20],
}

/// `struct fb_fix_screeninfo`
#[repr(C)]
#[derive(Default)]
struct FixInfo {
    id: [u8; 16],
    smem_start: libc::c_ulong,
    smem_len: u32,
    kind: [u32; 3],
    pan_steps: [u16; 3],
    line_length: u32,
    mmio_start: libc::c_ulong,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

// Sizes fixed by the 64-bit kernel ABI.
const _: () = assert!(size_of::<VarInfo>() == 160 && size_of::<FixInfo>() == 80);

struct Screen {
    device: File,
    var: VarInfo,
    stride: usize,
    memory: *mut u8,
    memory_len: usize,
    /// Two pages: draw on the hidden one, then flip.
    flip: bool,
    original_yoffset: u32,
}

impl Screen {
    fn open() -> Result<Self, String> {
        let path = "/dev/fb0";
        let err = |what: &str, e: Error| format!("{path}: {what}: {e}");
        let device = File::options().read(true).write(true).open(path).map_err(|e| err("open", e))?;
        let (mut var, mut fix) = (VarInfo::default(), FixInfo::default());
        // SAFETY: each struct is the one its request fills in.
        unsafe {
            ioctl(&device, FBIOGET_VSCREENINFO, &mut var).map_err(|e| err("mode", e))?;
            ioctl(&device, FBIOGET_FSCREENINFO, &mut fix).map_err(|e| err("memory", e))?;
        }
        println!(
            "screen: {}x{} (virtual {}x{}) {} bpp, r{} g{} b{} a{}, stride {}",
            var.xres, var.yres, var.xres_virtual, var.yres_virtual, var.bits_per_pixel,
            var.red.offset, var.green.offset, var.blue.offset, var.alpha.offset, fix.line_length
        );

        let stride = fix.line_length as usize;
        let page = stride * var.yres as usize;
        let memory_len = fix.smem_len as usize;
        let bytes = var.bits_per_pixel as usize / 8;
        if !matches!(var.bits_per_pixel, 16 | 32)
            || stride < var.xres as usize * bytes
            || memory_len < page * (var.yoffset / var.yres.max(1) + 1) as usize
        {
            return Err(format!("{path}: unsupported screen mode"));
        }

        // SAFETY: a fresh shared mapping of the whole framebuffer.
        let memory = unsafe {
            let access = libc::PROT_READ | libc::PROT_WRITE;
            libc::mmap(std::ptr::null_mut(), memory_len, access, libc::MAP_SHARED, device.as_raw_fd(), 0)
        };
        if memory == libc::MAP_FAILED {
            return Err(err("mmap", Error::last_os_error()));
        }
        let flip = var.yres_virtual >= var.yres * 2 && memory_len >= page * 2;
        println!("page flipping: {flip}");
        let original_yoffset = var.yoffset;
        Ok(Screen { device, var, stride, memory: memory.cast(), memory_len, flip, original_yoffset })
    }

    fn present(&mut self, canvas: &Canvas) {
        let height = self.var.yres;
        let page_len = self.stride * height as usize;
        let current = self.var.yoffset / height;
        let page = if self.flip { (current == 0) as u32 } else { current };

        if !self.flip {
            self.wait_vsync();
        }
        // SAFETY: `memory` maps `memory_len` bytes for as long as `self` lives.
        let memory = unsafe { std::slice::from_raw_parts_mut(self.memory, self.memory_len) };
        blit(&mut memory[page as usize * page_len..][..page_len], self.stride, &self.var, canvas);

        if self.flip {
            self.var.yoffset = page * height;
            // SAFETY: the request takes a VarInfo.
            if let Err(e) = unsafe { ioctl(&self.device, FBIOPAN_DISPLAY, &mut self.var) } {
                println!("cannot flip pages ({e}), drawing directly");
                self.flip = false;
                self.var.yoffset = current * height;
            }
            self.wait_vsync();
        }
    }

    /// Best effort: the main loop limits the speed if this does nothing.
    fn wait_vsync(&self) {
        // SAFETY: the request takes a u32 screen number.
        let _ = unsafe { ioctl(&self.device, FBIO_WAITFORVSYNC, &mut 0u32) };
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // Hand the screen back to the menu, black and as we found it.
        self.var.yoffset = self.original_yoffset;
        // SAFETY: we own the mapping, and nothing uses it after this.
        unsafe {
            std::ptr::write_bytes(self.memory, 0, self.memory_len);
            let _ = ioctl(&self.device, FBIOPAN_DISPLAY, &mut self.var);
            libc::munmap(self.memory.cast(), self.memory_len);
        }
    }
}

/// Copies the canvas to the middle of a framebuffer page, converting colours.
fn blit(page: &mut [u8], stride: usize, var: &VarInfo, canvas: &Canvas) {
    let (xres, yres) = (var.xres as usize, var.yres as usize);
    let (w, h) = (WIDTH.min(xres), HEIGHT.min(yres));
    let (left, top) = ((xres - w) / 2, (yres - h) / 2);

    // Bits that carry no colour are alpha or unused; all ones means opaque.
    let opaque = !(var.red.pack(255) | var.green.pack(255) | var.blue.pack(255));
    let convert = |p: u32| {
        opaque | var.red.pack((p >> 16) & 255) | var.green.pack((p >> 8) & 255) | var.blue.pack(p & 255)
    };

    let bytes = var.bits_per_pixel as usize / 8;
    for (line, source) in page.chunks_exact_mut(stride).skip(top).zip(canvas.pixels.as_chunks::<WIDTH>().0).take(h) {
        let line = &mut line[left * bytes..][..w * bytes];
        if bytes == 4 {
            for (out, &p) in line.as_chunks_mut::<4>().0.iter_mut().zip(source) {
                out.copy_from_slice(&convert(p).to_ne_bytes());
            }
        } else {
            for (out, &p) in line.as_chunks_mut::<2>().0.iter_mut().zip(source) {
                out.copy_from_slice(&(convert(p) as u16).to_ne_bytes());
            }
        }
    }
}

// ---------------------------------------------------------------- controls

/// Position of a stick, ignoring its imprecise centre.
fn tilt(value: i16) -> f32 {
    let v = value as f32 / 32767.0;
    if v.abs() < DEADZONE { 0.0 } else { v }
}

/// Name of the built-in controls.
const PAD_NAME: &[u8] = b"ANBERNIC-keys";
const JSIOCGNAME_64: u32 = 0x8040_6a13;
const JSIOCGAXMAP: u32 = 0x8040_6a32;
const DEADZONE: f32 = 0.25;

/// Button numbers on the stock firmware (other firmwares differ).
#[allow(dead_code)] // The unused ones are here for when the game needs them.
mod btn {
    pub const A: usize = 0;
    pub const B: usize = 1;
    pub const Y: usize = 2;
    pub const X: usize = 3;
    pub const L1: usize = 4;
    pub const R1: usize = 5;
    pub const SELECT: usize = 6;
    pub const START: usize = 7;
    pub const MENU_HOLD: usize = 8;
    pub const MENU: usize = 13;
}

struct Pad {
    device: File,
    /// Kernel ABS_* code of each axis number.
    axis_codes: [u8; 64],
    /// Numbers of the right stick's two axes.
    right_axes: [Option<usize>; 2],
    stick: [f32; 2],
    right: [f32; 2],
    dpad: [f32; 2],
    buttons: [bool; 32],
}

impl Pad {
    fn open() -> Result<Self, String> {
        // Usually js0, but a Bluetooth pad may have taken that number.
        for i in 0..8 {
            let path = format!("/dev/input/js{i}");
            let options = File::options().read(true).custom_flags(libc::O_NONBLOCK).open(&path);
            let Ok(device) = options else { continue };
            let (mut name, mut axis_codes) = ([0u8; 64], [0u8; 64]);
            // SAFETY: both requests fill in up to 64 bytes.
            let ok = unsafe {
                ioctl(&device, JSIOCGNAME_64, &mut name).is_ok()
                    && ioctl(&device, JSIOCGAXMAP, &mut axis_codes).is_ok()
            };
            println!("{path}: {}", String::from_utf8_lossy(&name).trim_end_matches('\0'));
            if ok && name.starts_with(PAD_NAME) {
                return Ok(Pad::new(device, axis_codes));
            }
        }
        Err("built-in controls not found in /dev/input/js*".into())
    }

    fn new(device: File, axis_codes: [u8; 64]) -> Self {
        // Drivers call the right stick either RX and RY, or Z and RZ. Where both
        // exist, the latter are analogue triggers.
        const PAIRS: [[u8; 2]; 2] = [[3, 4], [2, 5]];
        let find = |pair: [u8; 2]| pair.map(|code| axis_codes.iter().position(|&c| c == code));
        let right_axes = PAIRS.map(find).into_iter().find(|p| p.iter().all(Option::is_some)).unwrap_or([None; 2]);
        println!("axis codes: {:?}, right stick: {right_axes:?}", &axis_codes[..8]);
        Pad { device, axis_codes, right_axes, right: [0.0; 2], stick: [0.0; 2], dpad: [0.0; 2], buttons: [false; 32] }
    }

    fn read(&mut self) -> Controls {
        // The driver only returns whole events, and an error when none are left.
        let mut event = [0u8; 8];
        while let Ok(8) = self.device.read(&mut event) {
            self.apply(event);
        }
        let b = |i: usize| self.buttons[i];
        Controls {
            dx: (self.stick[0] + self.dpad[0]).clamp(-1.0, 1.0),
            dy: (self.stick[1] + self.dpad[1]).clamp(-1.0, 1.0),
            aim_x: self.right[0],
            aim_y: self.right[1],
            brace: b(btn::A) || b(btn::B) || b(btn::L1) || b(btn::R1),
            start: b(btn::START),
            confirm: b(btn::A),
            back: b(btn::B),
            quit: b(btn::MENU) || b(btn::MENU_HOLD) || (b(btn::START) && b(btn::SELECT)),
        }
    }

    /// `struct js_event`: time u32, value i16, type u8, number u8.
    fn apply(&mut self, e: [u8; 8]) {
        const BUTTON: u8 = 1;
        const AXIS: u8 = 2;
        const INIT: u8 = 0x80; // set on the initial state report
        const ABS_HAT0X: u8 = 0x10;
        const ABS_HAT0Y: u8 = 0x11;

        let value = i16::from_ne_bytes([e[4], e[5]]);
        let number = e[7] as usize;
        match e[6] & !INIT {
            BUTTON => {
                if let Some(b) = self.buttons.get_mut(number) {
                    *b = value != 0;
                }
            }
            AXIS => match (number, self.axis_codes.get(number)) {
                (_, Some(&ABS_HAT0X)) => self.dpad[0] = (value as f32).signum() * (value != 0) as i32 as f32,
                (_, Some(&ABS_HAT0Y)) => self.dpad[1] = (value as f32).signum() * (value != 0) as i32 as f32,
                (0 | 1, _) => {
                    self.stick[number] = tilt(value);
                }
                _ => {
                    if let Some(i) = self.right_axes.iter().position(|&a| a == Some(number)) {
                        self.right[i] = tilt(value);
                    }
                }
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(offset: u32, length: u32) -> Channel {
        Channel { offset, length, msb_right: 0 }
    }

    #[test]
    fn blit_converts_and_centres() {
        let mut canvas = Canvas::new();
        canvas.clear(0x112233);
        let mut var = VarInfo { xres: 644, yres: 482, bits_per_pixel: 32, ..Default::default() };
        (var.red, var.green, var.blue) = (channel(16, 8), channel(8, 8), channel(0, 8));
        let stride = 660 * 4;
        let mut page = vec![0u8; stride * 482];
        blit(&mut page, stride, &var, &canvas);
        let at = |x: usize, y: usize| u32::from_ne_bytes(page[y * stride + x * 4..][..4].try_into().unwrap());
        assert_eq!((at(1, 1), at(2, 1), at(641, 480), at(642, 480)), (0, 0xff112233, 0xff112233, 0));
        assert_eq!((at(2, 0), at(2, 481)), (0, 0));
    }

    #[test]
    fn blit_supports_rgb565_and_smaller_screens() {
        let mut canvas = Canvas::new();
        canvas.clear(0xff00ff);
        let mut var = VarInfo { xres: 320, yres: 240, bits_per_pixel: 16, ..Default::default() };
        (var.red, var.green, var.blue) = (channel(11, 5), channel(5, 6), channel(0, 5));
        let mut page = vec![0u8; 640 * 240];
        blit(&mut page, 640, &var, &canvas);
        assert!(page.chunks(2).all(|p| u16::from_ne_bytes([p[0], p[1]]) == 0xf81f));
    }

    #[test]
    fn finds_the_right_stick() {
        let axes = |codes: &[u8]| {
            let mut all = [0u8; 64];
            all[..codes.len()].copy_from_slice(codes);
            Pad::new(File::open("/dev/null").unwrap(), all).right_axes
        };
        assert_eq!(axes(&[0, 1, 3, 4, 16, 17]), [Some(2), Some(3)]);
        assert_eq!(axes(&[0, 1, 2, 5, 16, 17]), [Some(2), Some(3)]);
        assert_eq!(axes(&[0, 1, 2, 3, 4, 5]), [Some(3), Some(4)], "with triggers");
        assert_eq!(axes(&[0, 1, 16, 17]), [None, None]);
    }

    #[test]
    fn pad_events() {
        let mut codes = [0u8; 64];
        codes[..6].copy_from_slice(&[0, 1, 2, 5, 0x10, 0x11]);
        let mut pad = Pad::new(File::open("/dev/null").unwrap(), codes);
        let mut send = |value: i16, kind, number| {
            let v = value.to_ne_bytes();
            pad.apply([0, 0, 0, 0, v[0], v[1], kind, number]);
            pad.read()
        };
        assert_eq!(send(3000, 0x82, 0).dx, 0.0, "deadzone");
        assert_eq!(send(-32767, 2, 0).dx, -1.0, "stick");
        assert_eq!(send(0, 2, 0).dx, 0.0);
        assert_eq!(send(32767, 2, 5).dy, 1.0, "d-pad");
        assert_eq!(send(0, 2, 5).dy, 0.0);
        assert_eq!(send(32767, 2, 3).aim_y, 1.0, "right stick");
        assert_eq!(send(0, 2, 3), Controls::default());
        assert_eq!(send(32767, 2, 7), Controls::default(), "unused axis");
        assert!(send(1, 1, 0).brace);
        let c = send(1, 1, 7);
        assert!(c.start && !c.quit);
        assert!(send(1, 1, 6).quit, "start + select");
        send(1, 1, 200); // out of range: ignored
    }
}
