/* Minimal <stdio.h> for bare-metal builds of NOVAS.

   A bare-metal target has no C library. This header declares only the
   functions that NOVAS calls. The crate implements them in Rust (see
   src/lib.rs). The novas_ prefix prevents a collision with the C library
   of a firmware. */

#ifndef NOVAS_FREESTANDING_STDIO_H
#define NOVAS_FREESTANDING_STDIO_H

#include <stddef.h>

typedef struct novas_file FILE;

#define SEEK_SET 0

#define fopen novas_fopen
#define fclose novas_fclose
#define fread novas_fread
#define fseek novas_fseek

FILE *fopen (const char *path, const char *mode);
int fclose (FILE *stream);
size_t fread (void *ptr, size_t size, size_t nmemb, FILE *stream);
int fseek (FILE *stream, long offset, int whence);

#endif
