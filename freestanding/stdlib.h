/* Minimal <stdlib.h> for bare-metal builds of NOVAS. See stdio.h. */

#ifndef NOVAS_FREESTANDING_STDLIB_H
#define NOVAS_FREESTANDING_STDLIB_H

#include <stddef.h>

#define malloc novas_malloc
#define calloc novas_calloc
#define free novas_free

void *malloc (size_t size);
void *calloc (size_t nmemb, size_t size);
void free (void *ptr);

/* The compiler expands abs inline. */
int abs (int value);

#endif
