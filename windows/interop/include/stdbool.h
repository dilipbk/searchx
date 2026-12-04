/*
 * A stand-in for the C standard header, used only when generating the C#
 * declarations (see generate.rsp), so that what is generated does not depend on
 * which Clang or Windows SDK the machine has. Declares only what ferrolight.h uses.
 */
#define bool _Bool
#define true 1
#define false 0
