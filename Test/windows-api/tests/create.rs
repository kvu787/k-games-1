// Library/windows-api's create: that it hands a function the interface's IID
// and a place for the object, and turns what the function gives into the
// interface, or into the error that it failed with.

use windows_api::create;
use windows_bindings_raw::{CreateDXGIFactory2, IDXGIFactory6};
use windows_core::{HRESULT, Interface};

// E_INVALIDARG, which a function could fail with.
const INVALID_ARGUMENT: HRESULT = HRESULT(0x80070057_u32 as i32);
// E_POINTER, which create gives when a function succeeds without an object.
const NO_OBJECT: HRESULT = HRESULT(0x80004003_u32 as i32);

#[test]
fn it_creates_the_interface_that_it_asks_for() {
    let factory = unsafe {
        create::<IDXGIFactory6>(|iid, factory| {
            assert_eq!(*iid, IDXGIFactory6::IID);
            CreateDXGIFactory2(0, iid, factory)
        })
    };
    assert!(factory.is_ok(), "{factory:?}");
}

#[test]
fn a_failure_is_the_functions_error() {
    let error = unsafe { create::<IDXGIFactory6>(|_, _| INVALID_ARGUMENT) }.unwrap_err();
    assert_eq!(error.code(), INVALID_ARGUMENT);
}

#[test]
fn a_success_without_an_object_is_an_error() {
    let error = unsafe { create::<IDXGIFactory6>(|_, _| HRESULT(0)) }.unwrap_err();
    assert_eq!(error.code(), NO_OBJECT);
}
