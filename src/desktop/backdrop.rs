use std::{cell::RefCell, collections::HashMap};
use windows::{
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{
        IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
    },
    System::{DispatcherQueue, DispatcherQueueController},
    UI::Composition::{
        CompositionEffectBrush, CompositionEffectSourceParameter, CompositionGetValueStatus,
        Compositor, Desktop::DesktopWindowTarget, SpriteVisual,
    },
    UI::ViewManagement::UISettings,
    Win32::{
        Foundation::{E_INVALIDARG, HWND},
        Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute},
        System::WinRT::{
            Composition::ICompositorDesktopInterop,
            CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
            Graphics::Direct2D::{
                GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
                IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
            },
        },
    },
    core::{Error, GUID, HSTRING, Interface, PCWSTR, implement},
};
use windows_collections::IIterable;
use windows_numerics::Vector2;

// CLSID_D2D1GaussianBlur from d2d1effects.h. Only the effect descriptor is needed here.
const GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlur {
    name: std::sync::Mutex<HSTRING>,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for GaussianBlur_Impl {}
impl IGraphicsEffect_Impl for GaussianBlur_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self
            .name
            .lock()
            .map_err(|_| Error::from(E_INVALIDARG))?
            .clone())
    }

    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        *self.name.lock().map_err(|_| Error::from(E_INVALIDARG))? = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlur_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(GAUSSIAN_BLUR)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        if name.is_null()
            || index.is_null()
            || mapping.is_null()
            || !unsafe { name.to_string() }.is_ok_and(|value| value == "BlurAmount")
        {
            return Err(Error::from(E_INVALIDARG));
        }
        unsafe {
            index.write(0);
            mapping.write(GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT);
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(1.0)?,
            1 => PropertyValue::CreateUInt32(1)?, // D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED
            2 => PropertyValue::CreateUInt32(1)?, // D2D1_BORDER_MODE_HARD
            _ => return Err(Error::from(E_INVALIDARG)),
        }
        .cast()
    }

    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(Error::from(E_INVALIDARG))
        }
    }

    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

struct Backdrop {
    _compositor: Compositor,
    _target: DesktopWindowTarget,
    brush: CompositionEffectBrush,
    visual: SpriteVisual,
}

fn blur_curve(strength: u8) -> (f32, f32) {
    let normalized = f32::from(strength.min(100)) / 100.0;
    let ramp = (normalized / 0.20).min(1.0);
    // A host backdrop can have a visible baseline when activated. Fade its
    // native contribution over the low end while increasing the real radius.
    (
        60.0 * normalized.powf(1.5),
        ramp * ramp * (3.0 - 2.0 * ramp),
    )
}

thread_local! {
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
    static WINDOWS: RefCell<HashMap<String, (isize, Backdrop)>> = RefCell::new(HashMap::new());
}

fn enable_host_brush(hwnd: HWND, enable: bool) -> windows::core::Result<()> {
    let flag = i32::from(enable);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            (&raw const flag).cast(),
            4,
        )
    }
}

impl Backdrop {
    fn new(hwnd: HWND) -> windows::core::Result<Self> {
        if DispatcherQueue::GetForCurrentThread().is_err() {
            let dispatcher = unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })?
            };
            QUEUE.with(|queue| queue.replace(Some(dispatcher)));
        }
        let compositor = Compositor::new()?;
        let source = HSTRING::from("HostBackdrop");
        let descriptor: IGraphicsEffect = GaussianBlur {
            name: std::sync::Mutex::new(HSTRING::from("Blur")),
            source: CompositionEffectSourceParameter::Create(&source)?.cast()?,
        }
        .into();
        let properties: IIterable<HSTRING> = vec![HSTRING::from("Blur.BlurAmount")].into();
        let factory = compositor.CreateEffectFactoryWithProperties(&descriptor, &properties)?;
        factory.ExtendedError()?.ok()?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(&source, &compositor.CreateHostBackdropBrush()?)?;
        let visual = compositor.CreateSpriteVisual()?;
        visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        visual.SetIsVisible(false)?;
        visual.SetBrush(&brush)?;
        // A non-topmost target composites underneath the windowed WebView2 child.
        let target = unsafe {
            compositor
                .cast::<ICompositorDesktopInterop>()?
                .CreateDesktopWindowTarget(hwnd, false)?
        };
        target.SetRoot(&visual)?;
        Ok(Self {
            _compositor: compositor,
            _target: target,
            brush,
            visual,
        })
    }

    fn radius(&self, strength: u8) -> windows::core::Result<()> {
        if strength == 0 {
            self.visual.SetOpacity(0.0)?;
            self.visual.SetIsVisible(false)?;
            return if self.visual.IsVisible()? {
                Err(Error::from(E_INVALIDARG))
            } else {
                Ok(())
            };
        }
        let property = HSTRING::from("Blur.BlurAmount");
        let (radius, opacity) = blur_curve(strength);
        let properties = self.brush.Properties()?;
        properties.InsertScalar(&property, radius)?;
        let mut actual = 0.0;
        if properties.TryGetScalar(&property, &mut actual)? != CompositionGetValueStatus::Succeeded
            || (actual - radius).abs() > 0.01
        {
            return Err(Error::from(E_INVALIDARG));
        }
        self.visual.SetOpacity(opacity)?;
        if (self.visual.Opacity()? - opacity).abs() > 0.001 {
            return Err(Error::from(E_INVALIDARG));
        }
        self.visual.SetIsVisible(true)
    }
}

#[cfg(test)]
mod tests {
    use super::blur_curve;
    #[test]
    fn native_blur_starts_gently_and_increases_monotonically() {
        assert_eq!(blur_curve(0), (0.0, 0.0));
        assert_eq!(blur_curve(100), (60.0, 1.0));
        assert!(blur_curve(1).0 < 0.1 && blur_curve(1).1 < 0.01);
        for strength in 1..=100 {
            let (previous_radius, previous_opacity) = blur_curve(strength - 1);
            let (radius, opacity) = blur_curve(strength);
            assert!(radius > previous_radius && opacity >= previous_opacity && opacity <= 1.0);
        }
    }
}

pub fn set(window: &tauri::WebviewWindow, strength: u8) -> Result<(), String> {
    let hwnd = HWND(window.hwnd().map_err(|error| error.to_string())?.0.cast());
    WINDOWS.with(|slot| {
        let mut windows = slot.borrow_mut();
        let label = window.label();
        let handle = hwnd.0 as isize;
        if windows
            .get(label)
            .is_some_and(|(stored, _)| *stored != handle)
        {
            windows.remove(label);
        }
        if !windows.contains_key(label) && strength == 0 {
            return Ok(());
        }
        if strength==0 {
            if let Some((_,backdrop))=windows.remove(label){let _=backdrop.radius(0);}
            return enable_host_brush(hwnd,false).map_err(|error|error.to_string());
        }
        // Windows may render a solid host backdrop when its transparency policy is off.
        // Keep the ordinary transparent window usable instead of drawing that opaque layer.
        if UISettings::new().and_then(|settings|settings.AdvancedEffectsEnabled()).is_ok_and(|enabled|!enabled){
            if let Some((_,backdrop))=windows.remove(label){let _=backdrop.radius(0);}
            let _=enable_host_brush(hwnd,false);
            return Err("В Windows отключены эффекты прозрачности. Включите их в системных настройках для размытия фона.".into());
        }
        if !windows.contains_key(label) {
            enable_host_brush(hwnd, true).map_err(|error| error.to_string())?;
            match Backdrop::new(hwnd) {
                Ok(backdrop) => {
                    windows.insert(label.to_owned(), (handle, backdrop));
                }
                Err(error) => {
                    let _ = enable_host_brush(hwnd, false);
                    return Err(error.to_string());
                }
            }
        }
        let (_, backdrop) = windows.get(label).expect("initialized backdrop");
        backdrop.radius(strength).map_err(|error| error.to_string())
    })
}

pub fn remove(label: &str) {
    WINDOWS.with(|slot| {
        slot.borrow_mut().remove(label);
    });
}
