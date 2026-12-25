use super::{DrawError, pause::pause};
use crate::{SharedDevice, device::SharedObject};
use std::{
    mem::swap,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{S_FALSE, S_OK},
        Graphics::Direct3D9::{
            D3DGETDATA_FLUSH, D3DISSUE_END, D3DQUERYTYPE_EVENT, IDirect3DQuery9,
        },
    },
    core::{Interface, Result},
};

/// Event queries by which the draw thread waits until the GPU has finished a frame.
///
/// It does so before `Present`, which would otherwise wait itself, with the device's lock held. The
/// game's thread needs that lock for each call that goes straight to Direct3D.
///
/// On the Deck it waits for the frame before instead. The GPU then draws one frame while the draw thread prepares the
/// next, so the times of both do not add up. DXVK's `Present` waits only for older frames than that.
pub(super) struct GpuFence {
    newest: SharedObject<IDirect3DQuery9>,
    /// The query of the frame before, on the Deck.
    previous: Option<SharedObject<IDirect3DQuery9>>,
}

impl GpuFence {
    const TIMEOUT: Duration = Duration::from_secs(1);

    pub fn new(device: &SharedDevice) -> Result<Self> {
        let new_query = || -> Result<_> {
            let query = unsafe { device.CreateQuery(D3DQUERYTYPE_EVENT) }?;
            Ok(device.share(query))
        };
        Ok(Self {
            newest: new_query()?,
            previous: cfg!(feature = "deck").then(new_query).transpose()?,
        })
    }

    /// Each call asks for a flush. DXVK may ignore the first one, while the GPU is still busy with earlier frames, and
    /// would never submit the frame if no other call asked again. If everything is submitted, a flush does nothing.
    fn is_pending(query: &IDirect3DQuery9) -> Result<bool> {
        let get_data = Interface::vtable(query).GetData;
        match unsafe { get_data(query.as_raw(), null_mut(), 0, D3DGETDATA_FLUSH) } {
            S_OK => Ok(false),
            S_FALSE => Ok(true),
            error => Err(error.into()),
        }
    }

    /// Ends a frame. Waits until the GPU has done all that was issued so far, or on the Deck all that was at the call
    /// before.
    pub fn end_frame(&mut self) -> std::result::Result<(), DrawError> {
        if let Some(previous) = &mut self.previous {
            swap(&mut self.newest, previous);
        }
        unsafe { self.newest.Issue(D3DISSUE_END) }?;
        let start = Instant::now();
        while Self::is_pending(self.previous.as_ref().unwrap_or(&self.newest))? {
            if start.elapsed() > Self::TIMEOUT {
                return Err(DrawError::GpuTimeout);
            }
            pause(Self::TIMEOUT);
        }
        Ok(())
    }
}
