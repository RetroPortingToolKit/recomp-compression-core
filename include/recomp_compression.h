#ifndef RECOMP_COMPRESSION_H
#define RECOMP_COMPRESSION_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
enum rcc_format { RCC_YAZ0=1, RCC_MIO0, RCC_YAY0, RCC_LZ10, RCC_LZ11, RCC_VPK0,
                  RCC_KOSINSKI, RCC_SAXMAN, RCC_TOKEN_LZSS, RCC_GAM, RCC_ENIGMA, RCC_NEMESIS, RCC_FLAGGED_LZ };
enum rcc_flags { RCC_VALIDATE=1, RCC_ALLOW_EMPTY=2, RCC_CLIP_LAST_MATCH=4,
                 /* MIO0 only: byte flags end at the first link offset. */
                 RCC_MIO0_BYTE_FLAGS=8,
                 /* Saxman only: distance zero denotes the previous 4 KiB lap. */
                 RCC_SAXMAN_FULL_WINDOW=16 };
enum rcc_error { RCC_OK=0, RCC_HEADER, RCC_TRUNCATED, RCC_SIZE, RCC_DISTANCE,
                 RCC_OVERRUN, RCC_TREE, RCC_ALLOCATION, RCC_ARGUMENT };
typedef struct rcc_buffer {
    const uint8_t *data;
    size_t size, consumed;
} rcc_buffer;
/* Pass SIZE_MAX for an unspecified expected size. On error result is untouched.
   Release a successful result once, before reusing it. Validation returns NULL data. */
uint32_t rcc_decode_v1(uint32_t format, const uint8_t *input, size_t len,
                       size_t limit, size_t expected, uint32_t flags, rcc_buffer *result);
/* GAM completes the last token. limit includes any overrun of the header size.
   flags holds the final 16-bit descriptor and the next bit index in bits 16..20. */
typedef struct rcc_gam_state { uint32_t size, flags; } rcc_gam_state;
uint32_t rcc_decode_gam_v1(const uint8_t *input, size_t len, size_t limit,
                           rcc_buffer *result, rcc_gam_state *state);
void rcc_release_v1(rcc_buffer *result);
#ifdef __cplusplus
}
#endif
#endif
