#include <vise.hpp>
#include <windows.h>
#include <array>
#include <string_view>

// VISE owns event delivery. The mod DLL owns all game work and never calls Luau.
namespace {
using Send = void(__cdecl*)(const char*, size_t);
using Poll = size_t(__cdecl*)(char*, size_t);
vise_handle_t listener{}, ticker{};
Send send_command{};
Poll read_event{};

void VISE_CALL receive(void*, vise_str_view_t, vise_str_view_t payload) {
    if (send_command && payload.data && payload.len <= 160)
        send_command(payload.data, payload.len);
}
void VISE_CALL tick(void* ctx, double) {
    auto host = vise::Host(static_cast<const vise_host_api_v1*>(ctx));
    if (!read_event) {
        HMODULE mod = GetModuleHandleW(L"vice_all_you_can_buy.dll");
        if (!mod) return;
        auto get = reinterpret_cast<Poll>(GetProcAddress(mod,"vice_shop_event_v1"));
        auto send = reinterpret_cast<Send>(GetProcAddress(mod,"vice_shop_request_v1"));
        if (!get || !send) return;
        read_event = get;
        send_command = send;
        host.log(VISE_LOG_INFO,"Vice shop events connected");
    }
    std::array<char,4096> buf;
    for (int i=0; i<8; ++i) {
        const auto n = read_event(buf.data(),buf.size());
        if (!n || n>buf.size()) break;
        host.emit_event("vice:reply", std::string_view(buf.data(),n), VISE_EVENT_EMIT_DEFERRED);
    }
}
}
VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info) {
    vise::Host api(host);
    auto code = api.check();
    if (code != VISE_OK) return code;
    code = vise::fill_info(info,"vice-shop-events","1.0.0","Vice All you Can Buy");
    if (code != VISE_OK) return code;
    code = api.subscribe_event("vice:request",&receive,nullptr,&listener);
    if (code != VISE_OK) return code;
    return api.register_tick(&tick,const_cast<vise_host_api_v1*>(host),&ticker);
}
VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host) {
    vise::Host api(host);
    if (ticker.id) api.unregister_tick(ticker);
    if (listener.id) api.unsubscribe_event(listener);
    send_command=nullptr;
    read_event=nullptr;
}
