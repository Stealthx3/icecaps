// SPDX-License-Identifier: LGPL-2.1-or-later
// Compiled only, against the real headers: each answer in functions.h must fit what the function returns, and the
// numbers syslibs.c writes out must be the libraries' own.
#include <alsa/asoundlib.h>
#include <pipewire/pipewire.h>
#include <pulse/pulseaudio.h>
#include <xcb/xcb.h>
#include <xcb/xcbext.h>
#include <cerrno>
#include <type_traits>

template <class R, class... A> R returned(R (*)(A...));
template <class R, class... A> R returned(R (*)(A..., ...));
template <class R> constexpr bool is_error = std::is_integral_v<R> && std::is_signed_v<R>;

template <class R> constexpr bool nothing = std::is_void_v<R>;
template <class R> constexpr bool null = std::is_pointer_v<R>;
template <class R> constexpr bool no_object = std::is_integral_v<R> || std::is_enum_v<R>;
template <class R> constexpr bool pw_error = is_error<R>;
template <class R> constexpr bool alsa_error = is_error<R>;
template <class R> constexpr bool pulse_error = is_error<R>;
template <class R> constexpr bool pulse_errno = std::is_same_v<R, int>;
template <class R> constexpr bool pulse_context_failed = std::is_same_v<R, pa_context_state_t>;
template <class R> constexpr bool pulse_cancelled = std::is_same_v<R, pa_operation_state_t>;
template <class R> constexpr bool pulse_version = std::is_same_v<R, const char *>;
template <class R> constexpr bool xcb_closes_fd = std::is_same_v<R, xcb_connection_t *>;
template <class R> constexpr bool xcb_error = std::is_same_v<R, int>;
template <class R> constexpr bool xcb_no_request = std::is_same_v<R, uint64_t>;

static_assert(PA_CONTEXT_FAILED == 5 && PA_OPERATION_CANCELLED == 2 && PA_ERR_NOTSUPPORTED == 19 && XCB_CONN_ERROR == 1);
static_assert(std::is_same_v<decltype(&xcb_connect_to_fd), xcb_connection_t *(*)(int, xcb_auth_info_t *)>, "the descriptor comes first");

#define PW(name, answer) static_assert(answer<decltype(returned(&name))>, #name " doesn't return that");
#define ALSA(name, answer, version) PW(name, answer)
#define PULSE(name, answer, version) PW(name, answer)
#define XCB PW
#include "../functions.h"
