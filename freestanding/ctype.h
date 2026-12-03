/* Minimal <ctype.h> for bare-metal builds of NOVAS. See stdio.h. */

#ifndef NOVAS_FREESTANDING_CTYPE_H
#define NOVAS_FREESTANDING_CTYPE_H

#define toupper novas_toupper

int toupper (int character);

#endif
