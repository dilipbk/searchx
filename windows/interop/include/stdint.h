/*
 * A stand-in for the C standard header, used only when generating the C#
 * declarations (see generate.rsp), so that what is generated does not depend on
 * which Clang or Windows SDK the machine has. Declares only what ferrolight.h uses.
 */
typedef unsigned char uint8_t;
typedef unsigned int uint32_t;
typedef long long int64_t;
typedef unsigned long long uint64_t;
