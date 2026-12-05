// The phone engine's C interface (mobile/core/src/ffi.rs). Strings in and out are UTF-8;
// every returned string is freed with ll_free.
#ifndef LABELCORE_H
#define LABELCORE_H
#include <stddef.h>
#include <stdint.h>

typedef int32_t (*ll_post_fn)(void *ctx, const char *url, const char *content_type,
                              const uint8_t *body, size_t body_len, uint8_t **out, size_t *out_len);
typedef int32_t (*ll_get_fn)(void *ctx, const char *url, uint8_t **out, size_t *out_len);
typedef void (*ll_free_fn)(uint8_t *ptr);

char *ll_start(const char *files, const char *cache, const char *fonts);
void ll_set_http(void *ctx, ll_post_fn post, ll_get_fn get, ll_free_fn free_fn);
char *ll_engine(const char *method, const char *args_json);
char *ll_cloud(const char *method, const char *args_json);
void ll_free(char *s);

#endif
