/* Minimal <string.h> for bare-metal builds of NOVAS. See stdio.h. */

#ifndef NOVAS_FREESTANDING_STRING_H
#define NOVAS_FREESTANDING_STRING_H

#include <stddef.h>

#define strcpy novas_strcpy

char *strcpy (char *destination, const char *source);

/* The Rust compiler runtime (compiler_builtins) supplies strlen. */
size_t strlen (const char *string);

#endif
