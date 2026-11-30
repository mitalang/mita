#include <stdint.h>
#include <stdio.h>
#include <string.h>

int64_t mita_test_add(int64_t a, int64_t b) {
    return a + b;
}

int64_t mita_test_sum4(int64_t a, int64_t b, int64_t c, int64_t d) {
    return a + b + c + d;
}

int64_t mita_test_negate(int64_t x) {
    return -x;
}

int64_t mita_test_forty_two(void) {
    return 42;
}

int64_t mita_test_strlen(const char *text) {
    return (int64_t)strlen(text);
}

const char *mita_test_greet(const char *name) {
    static char buffer[128];
    snprintf(buffer, sizeof(buffer), "hello %s", name);
    return buffer;
}

const char *mita_test_repeat(const char *text, int64_t count) {
    static char buffer[256];
    buffer[0] = '\0';
    for (int64_t i = 0; i < count && strlen(buffer) + strlen(text) < sizeof(buffer); i++) {
        strcat(buffer, text);
    }
    return buffer;
}
