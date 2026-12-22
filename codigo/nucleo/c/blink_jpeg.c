/* Lector JPEG de Chrome 153 (Blink JPEGImageReader, third_party/blink/renderer/platform/image-decoders/jpeg/
 * jpeg_image_decoder.cc) portado a C para el caso de la app: todo el archivo disponible de una vez y una sola
 * decodificación. Mismo origen suspendido (sin EOI falso), mismos parámetros (JDCT_ISLOW, suavizado de bloques,
 * muestreo «fancy»), mismo modo de imagen por pasadas para JPEG progresivo (se para al primer aviso «Corrupt JPEG»),
 * mismo tope de 100 pasadas, CMYK invertido con división entera y sin decodificación aritmética (Chromium no la compila).
 * Las filas que no llegan a decodificarse quedan transparentes, como el lienzo de Blink (ZeroFillPixelData). */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "jpeglib.h"
#include "jerror.h"

typedef struct {
  int estado;        /* 0: Chrome no puede abrirla (sin tamaño); 1: completa; 2: con tamaño pero fallida o incompleta */
  int w, h;
  unsigned char *rgba;   /* w*h*4, alfa 0 donde no se decodificó */
  int cmyk;
  unsigned char *icc; size_t icc_len;
  unsigned char *app1; size_t app1_len;   /* primer APP1 «Exif» */
  int color_space;   /* jpeg_color_space */
  int filas_cmyk;    /* con ICC, las cuatro tintas invertidas se convierten en Rust */
} bj_salida;

typedef struct { struct jpeg_error_mgr pub; jmp_buf salto; int corruptos; } bj_err;

static void bj_error_exit(j_common_ptr c) { longjmp(((bj_err *)c->err)->salto, -1); }
static void bj_emit(j_common_ptr c, int nivel) {
  if (nivel >= 0) return;
  bj_err *e = (bj_err *)c->err; e->pub.num_warnings++;
  const char *w = NULL; int code = e->pub.msg_code;
  if (code > 0 && code <= e->pub.last_jpeg_message) w = e->pub.jpeg_message_table[code];
  if (w && !strncmp("Corrupt JPEG", w, 12)) e->corruptos++;
}
/* el emit_message por defecto de libjpeg solo cuenta (y escribiría en stderr): lo imitamos sin escribir */
static void bj_emit_def(j_common_ptr c, int nivel) { if (nivel < 0) c->err->num_warnings++; }
static void bj_output(j_common_ptr c) { (void)c; }

typedef struct { struct jpeg_source_mgr pub; const JOCTET *datos; size_t len; size_t pos_sig; size_t reinicio; int reiniciar; const JOCTET *ultimo; } bj_src;

static void bj_init(j_decompress_ptr d) { (void)d; }
static void bj_update_restart(bj_src *s) {
  if (s->ultimo != s->pub.next_input_byte) { s->reinicio = s->pos_sig - s->pub.bytes_in_buffer; s->ultimo = s->pub.next_input_byte; }
}
static void bj_clear(bj_src *s) { s->pub.bytes_in_buffer = 0; s->pub.next_input_byte = NULL; s->ultimo = NULL; }
static boolean bj_fill(j_decompress_ptr d) {
  bj_src *s = (bj_src *)d->src;
  if (s->reiniciar) { s->reiniciar = 0; s->pos_sig = s->reinicio; } else bj_update_restart(s);
  if (s->pos_sig >= s->len) { s->reiniciar = 1; bj_clear(s); return FALSE; }
  size_t n = s->len - s->pos_sig; const JOCTET *p = s->datos + s->pos_sig;
  s->pos_sig += n; s->pub.bytes_in_buffer = n; s->pub.next_input_byte = p; s->ultimo = p; return TRUE;
}
static void bj_skip(j_decompress_ptr d, long n) {
  bj_src *s = (bj_src *)d->src;
  if (n <= 0) return;
  if ((size_t)n > s->pub.bytes_in_buffer) {
    /* Blink: next_read_position_ += num_bytes - bytes_in_buffer; ClearBuffer() */
    s->pos_sig += (size_t)n - s->pub.bytes_in_buffer; bj_clear(s);
  } else { s->pub.bytes_in_buffer -= (size_t)n; s->pub.next_input_byte += n; }
}
static void bj_term(j_decompress_ptr d) { (void)d; }
static void bj_progreso(j_common_ptr c) { if (((j_decompress_ptr)c)->input_scan_number >= 100) bj_error_exit(c); }

static int filas(j_decompress_ptr d, JSAMPARRAY m, bj_salida *o) {
  while (d->output_scanline < d->output_height) {
    int y = d->output_scanline;
    if (jpeg_read_scanlines(d, m, 1) != 1) return 0;
    unsigned char *f = o->rgba + (size_t)y * o->w * 4, *s = m[0];
    if (d->out_color_space == JCS_CMYK && o->icc_len) {
      memcpy(f, s, (size_t)o->w * 4);
      if (o->filas_cmyk < y + 1) o->filas_cmyk = y + 1;
    } else if (d->out_color_space == JCS_CMYK) {
      for (int x = 0; x < o->w; x++) { unsigned k = s[4 * x + 3]; f[4 * x] = s[4 * x] * k / 255; f[4 * x + 1] = s[4 * x + 1] * k / 255; f[4 * x + 2] = s[4 * x + 2] * k / 255; f[4 * x + 3] = 255; }
    } else memcpy(f, s, (size_t)o->w * 4);
  }
  return 1;
}

static int todas_vistas(j_decompress_ptr d) {
  if (d->coef_bits) { for (int c = 0; c < d->num_components; c++) if (d->coef_bits[c][0] == -1) return 0; return 1; }
  return jpeg_input_complete(d);
}

/* num = numerador de escala de libjpeg (1..8, denominador 8): la decodificación a escala de Blink
   (JPEGImageReader con SetSupportedDecodeSizes). mcu (si no es NULL) recibe {ancho MCU, alto MCU, ancho, alto}. */
int bj_decodificar_escala(const unsigned char *datos, size_t len, size_t max_px, int num, int *mcu, bj_salida *o) {
  memset(o, 0, sizeof *o);
  struct jpeg_decompress_struct d; bj_err e; bj_src s; memset(&s, 0, sizeof s); memset(&e, 0, sizeof e);
  struct jpeg_progress_mgr pm; memset(&pm, 0, sizeof pm);
  volatile int fase = 0; /* 0 cabecera, 1 con tamaño */
  d.err = jpeg_std_error(&e.pub); e.pub.error_exit = bj_error_exit; e.pub.emit_message = bj_emit_def; e.pub.output_message = bj_output;
  if (setjmp(e.salto)) { o->estado = fase ? 2 : 0; jpeg_destroy_decompress(&d); return o->estado; }
  jpeg_create_decompress(&d);
  s.datos = datos; s.len = len; d.src = &s.pub;
  s.pub.init_source = bj_init; s.pub.fill_input_buffer = bj_fill; s.pub.skip_input_data = bj_skip; s.pub.resync_to_restart = jpeg_resync_to_restart; s.pub.term_source = bj_term;
  d.progress = &pm; pm.progress_monitor = bj_progreso;
  jpeg_save_markers(&d, JPEG_APP0 + 1, 0xFFFF); jpeg_save_markers(&d, JPEG_APP0 + 2, 0xFFFF); jpeg_save_markers(&d, JPEG_APP0 + 11, 0xFFFF);
  if (jpeg_read_header(&d, TRUE) == JPEG_SUSPENDED) { jpeg_destroy_decompress(&d); return 0; }
  o->color_space = d.jpeg_color_space;
  switch (d.jpeg_color_space) {
    case JCS_YCbCr: case JCS_GRAYSCALE: case JCS_RGB: d.out_color_space = JCS_EXT_RGBA; break;
    case JCS_CMYK: case JCS_YCCK: d.out_color_space = JCS_CMYK; o->cmyk = 1; break;
    default: jpeg_destroy_decompress(&d); return 0;
  }
  /* ImageDecoder::SetSize: tamaño > 0 y w*h*4 representable (y el tope de píxeles que fije la app) */
  if (!d.image_width || !d.image_height || (size_t)d.image_width * d.image_height > max_px) { jpeg_destroy_decompress(&d); return 0; }
  /* marcadores guardados: ICC (APP2 «ICC_PROFILE», trozos en orden) y EXIF (APP1) */
  { size_t tot = 0; int nch = 0;
    for (jpeg_saved_marker_ptr m = d.marker_list; m; m = m->next) {
      if (m->marker == JPEG_APP0 + 1 && !o->app1 && m->data_length >= 6 && !memcmp(m->data, "Exif\0\0", 6)) { o->app1 = malloc(m->data_length); memcpy(o->app1, m->data, m->data_length); o->app1_len = m->data_length; }
      if (m->marker == JPEG_APP0 + 2 && m->data_length > 14 && !memcmp(m->data, "ICC_PROFILE\0", 12)) { tot += m->data_length - 14; nch++; }
    }
    if (nch) { /* se entregan los trozos tal cual y su orden se comprueba en Rust (como SkJpegMetadataDecoder) */
      size_t t2 = 0; for (jpeg_saved_marker_ptr m = d.marker_list; m; m = m->next) if (m->marker == JPEG_APP0 + 2 && m->data_length > 14 && !memcmp(m->data, "ICC_PROFILE\0", 12)) t2 += m->data_length + 4;
      o->icc = malloc(t2); o->icc_len = 0;
      for (jpeg_saved_marker_ptr m = d.marker_list; m; m = m->next) if (m->marker == JPEG_APP0 + 2 && m->data_length > 14 && !memcmp(m->data, "ICC_PROFILE\0", 12)) {
        unsigned L = m->data_length; memcpy(o->icc + o->icc_len, &L, 4); memcpy(o->icc + o->icc_len + 4, m->data, L); o->icc_len += L + 4; }
    } }
  if (mcu) { mcu[0] = d.max_h_samp_factor * DCTSIZE; mcu[1] = d.max_v_samp_factor * DCTSIZE; mcu[2] = d.image_width; mcu[3] = d.image_height; }
  fase = 1; o->w = d.image_width; o->h = d.image_height;
  d.scale_num = (num >= 1 && num <= 8) ? num : 8; d.scale_denom = 8; jpeg_calc_output_dimensions(&d);
  o->w = d.output_width; o->h = d.output_height;
  o->rgba = calloc((size_t)o->w * o->h, 4);
  if (!o->rgba) { o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
  d.buffered_image = jpeg_has_multiple_scans(&d);
  if (d.buffered_image) { e.pub.emit_message = bj_emit; e.corruptos = 0; }
  d.dct_method = JDCT_ISLOW; d.dither_mode = JDITHER_FS; d.do_fancy_upsampling = TRUE; d.do_block_smoothing = TRUE;
  d.enable_2pass_quant = FALSE; d.enable_external_quant = FALSE; d.enable_1pass_quant = FALSE; d.quantize_colors = FALSE; d.colormap = NULL;
  JSAMPARRAY m = (*d.mem->alloc_sarray)((j_common_ptr)&d, JPOOL_IMAGE, d.output_width * 4, 1);
  if (d.arith_code) bj_error_exit((j_common_ptr)&d);   /* Chromium compila libjpeg-turbo sin decodificación aritmética */
  if (!jpeg_start_decompress(&d)) { o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
  if (!d.buffered_image) {
    if (!filas(&d, m, o)) { o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
  } else {
    int status = 0, primera = todas_vistas(&d) ? d.input_scan_number : 0;
    do {
      if (e.corruptos) break;
      status = jpeg_consume_input(&d);
      if (status == JPEG_REACHED_SOS || status == JPEG_REACHED_EOI || status == JPEG_SUSPENDED)
        if (!primera && todas_vistas(&d)) primera = d.input_scan_number;
    } while (!(status == JPEG_SUSPENDED || status == JPEG_REACHED_EOI));
    if (!primera) { o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
    for (;;) {
      if (!d.output_scanline) {
        int scan = d.input_scan_number;
        if (!d.output_scan_number && scan > primera && status != JPEG_REACHED_EOI) --scan;
        if (!jpeg_start_output(&d, scan)) { o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
      }
      if (d.output_scanline == 0xffffff) d.output_scanline = 0;
      if (!filas(&d, m, o)) { if (!d.output_scanline) d.output_scanline = 0xffffff; o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
      if (d.output_scanline == d.output_height) {
        if (!jpeg_finish_output(&d)) { o->estado = 2; jpeg_destroy_decompress(&d); return 2; }
        if (jpeg_input_complete(&d) && d.input_scan_number == d.output_scan_number) break;
        d.output_scanline = 0;
      }
    }
  }
  o->estado = jpeg_finish_decompress(&d) ? 1 : 2;
  jpeg_destroy_decompress(&d);
  return o->estado;
}

int bj_decodificar(const unsigned char *datos, size_t len, size_t max_px, bj_salida *o) { return bj_decodificar_escala(datos, len, max_px, 8, NULL, o); }

void bj_liberar(bj_salida *o) { free(o->rgba); free(o->icc); free(o->app1); memset(o, 0, sizeof *o); }
