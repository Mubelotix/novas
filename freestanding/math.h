/* Minimal <math.h> for bare-metal builds of NOVAS. See stdio.h.

   The Rust compiler runtime (compiler_builtins) supplies these functions on
   targets without an operating system. They keep their standard names, thus
   the C math library of a firmware can supply them too. */

#ifndef NOVAS_FREESTANDING_MATH_H
#define NOVAS_FREESTANDING_MATH_H

double acos (double x);
double asin (double x);
double atan2 (double y, double x);
double cos (double x);
double exp (double x);
double fabs (double x);
double fmod (double x, double y);
double sin (double x);
double sqrt (double x);
double tan (double x);

#endif
