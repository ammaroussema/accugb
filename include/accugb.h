#ifndef ACCUGB_H
#define ACCUGB_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct AccuGbHandle AccuGbHandle;

void accugb_buffer_free(uint8_t *ptr, size_t len);

AccuGbHandle *accugb_new(
    const uint8_t *rom_ptr,
    size_t rom_len,
    uint8_t hardware_mode,
    uint8_t boot_mode
);
void accugb_free(AccuGbHandle *handle);

void accugb_run_frame(AccuGbHandle *handle);
void accugb_redraw(AccuGbHandle *handle);
void accugb_reset(AccuGbHandle *handle);

const uint8_t *accugb_frame_buffer_ptr(const AccuGbHandle *handle);
size_t accugb_frame_buffer_len(const AccuGbHandle *handle);
uint32_t accugb_frame_width(const AccuGbHandle *handle);
uint32_t accugb_frame_height(const AccuGbHandle *handle);

size_t accugb_drain_audio(AccuGbHandle *handle, float *out_ptr, size_t max_samples);
void accugb_set_sample_rate(AccuGbHandle *handle, uint32_t sample_rate_hz);
void accugb_set_highpass_mode(AccuGbHandle *handle, uint8_t mode);

void accugb_set_button(AccuGbHandle *handle, uint8_t button, bool pressed);

void accugb_set_gb_palette(AccuGbHandle *handle, uint8_t mode);
void accugb_set_gbc_color_correction(AccuGbHandle *handle, uint8_t mode);
void accugb_set_frame_blend(AccuGbHandle *handle, uint8_t mode);
void accugb_set_sgb_border(AccuGbHandle *handle, bool enabled);

uint8_t *accugb_save_sram(const AccuGbHandle *handle, size_t *out_len);
void accugb_load_sram(AccuGbHandle *handle, const uint8_t *data_ptr, size_t data_len);
bool accugb_sram_dirty(const AccuGbHandle *handle);
void accugb_clear_sram_dirty(AccuGbHandle *handle);

uint8_t *accugb_save_state(const AccuGbHandle *handle, size_t *out_len);
bool accugb_load_state(AccuGbHandle *handle, const uint8_t *data_ptr, size_t data_len);

uint8_t *accugb_export_bess(const AccuGbHandle *handle, size_t *out_len);
bool accugb_import_bess(AccuGbHandle *handle, const uint8_t *data_ptr, size_t data_len);

uint8_t *accugb_title(const AccuGbHandle *handle, size_t *out_len);
bool accugb_is_cgb(const AccuGbHandle *handle);
bool accugb_is_sgb(const AccuGbHandle *handle);
bool accugb_is_pocket_camera(const AccuGbHandle *handle);
bool accugb_rumble_on(const AccuGbHandle *handle);

void accugb_set_camera_frame(AccuGbHandle *handle, const uint8_t *frame_ptr, size_t frame_len);
void accugb_set_accelerometer(AccuGbHandle *handle, float x_g, float y_g);
void accugb_set_light_level(AccuGbHandle *handle, uint8_t level);

void accugb_set_workboy_enabled(AccuGbHandle *handle, bool enabled);
bool accugb_workboy_enabled(const AccuGbHandle *handle);
void accugb_workboy_set_key(AccuGbHandle *handle, uint8_t key);

uint8_t *accugb_take_print_jobs(AccuGbHandle *handle, size_t *out_len);

#ifdef __cplusplus
}
#endif

#endif
