/*
 * Shows the virtual RGB screen in the emulator window.
 *
 * QEMU runs with "-display none", so nothing ever asks esp_rgb to draw: the
 * guest's frame would reach the console surface only on a screendump. This
 * draws it on a timer while an update is pending and sends the surface to the
 * window over the virtual peripheral bus.
 *
 * A timer rather than one send per UPDATE_STATUS write, because a guest may
 * write that many times per frame and never waits for the copy.
 *
 * SPDX-License-Identifier: GPL-2.0-or-later
 */

#include "qemu/osdep.h"
#include "qemu/timer.h"
#include "hw/sysbus.h"
#include "hw/qdev-properties.h"
#include "ui/console.h"
#include "hw/display/esp_rgb.h"

#define ESP_RGB_WINDOW_INTERVAL_MS 33

static void esp_rgb_window_send(void *opaque)
{
    ESPRgbState *s = opaque;

    /* Copies the pending area from the guest into the console surface. */
    graphic_hw_update(s->con);

    DisplaySurface *surface = qemu_console_surface(s->con);
    esp_vpb_display_frame(&s->vpb,
                          surface_width(surface), surface_height(surface),
                          surface_stride(surface),
                          surface_bits_per_pixel(surface),
                          surface_data(surface));
}

void esp_rgb_window_pending(ESPRgbState *s)
{
    /* No peripheral server, no window: leave drawing to screendump. */
    if (!s->vpb.port || !s->update_area) {
        return;
    }
    if (!s->window_timer) {
        /* Host time: this paces the window, not anything the guest sees. */
        s->window_timer = timer_new_ms(QEMU_CLOCK_REALTIME,
                                       esp_rgb_window_send, s);
    }
    if (!timer_pending(s->window_timer)) {
        timer_mod(s->window_timer,
                  qemu_clock_get_ms(QEMU_CLOCK_REALTIME)
                  + ESP_RGB_WINDOW_INTERVAL_MS);
    }
}

static Property esp_rgb_window_properties[] = {
    /* TCP port of the external peripheral server; zero disables forwarding. */
    DEFINE_PROP_UINT16("vpb-port", ESPRgbState, vpb.port, 0),
    DEFINE_PROP_END_OF_LIST(),
};

void esp_rgb_window_class_init(DeviceClass *dc)
{
    device_class_set_props(dc, esp_rgb_window_properties);
}
