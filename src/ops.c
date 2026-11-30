#include <stdint.h>

static int32_t add(int32_t a, int32_t b) { return a + b; }
static int32_t negate(int32_t a) { return -a; }

// Two function pointers of different types, signed by C.
struct OpsTable {
  int32_t (*binop)(int32_t, int32_t);
  int32_t (*unop)(int32_t);
};

struct OpsTable ops = {add, negate};

// C calling a function pointer that Rust signed.
int32_t apply(int32_t (*f)(int32_t, int32_t), int32_t a, int32_t b) {
  return f(a, b);
}
