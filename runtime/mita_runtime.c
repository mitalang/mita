/*
 * Native runtime for the MITA MLIR backend.
 *
 * Value representation and behavior mirror the bytecode VM (see
 * src/vm/value.rs and src/vm/builtins.rs). Allocation is via malloc and is
 * never freed; the MVP accepts leaks (no GC). Fatal conditions — allocation
 * failure, type errors, division by zero, arity mismatch — call mita_panic
 * and abort, matching the VM's panic behavior.
 */

#include "mita_runtime.h"

#include <dlfcn.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/socket.h>
#include <netdb.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <errno.h>
#include <unistd.h>

#ifndef NSIG
#define NSIG 65
#endif

static mita_value make_tagged(int64_t tag, int64_t payload) {
    mita_value v;
    v.tag = tag;
    v.payload = payload;
    return v;
}

_Noreturn void mita_panic(const char *msg) {
    fprintf(stderr, "mita: %s\n", msg);
    abort();
}

static void *xmalloc(size_t n) {
    void *p = malloc(n);
    if (p == NULL) {
        mita_panic("out of memory");
    }
    return p;
}

mita_value mita_nil(void) {
    return make_tagged(MITA_TAG_NIL, 0);
}

mita_value mita_bool(int64_t v) {
    return make_tagged(MITA_TAG_BOOL, v ? 1 : 0);
}

mita_value mita_int(int64_t v) {
    return make_tagged(MITA_TAG_INT, v);
}

static mita_value make_string(int64_t tag, const char *data, int64_t len) {
    if (len < 0) {
        len = (int64_t)strlen(data);
    }
    struct mita_string *s = (struct mita_string *)xmalloc(sizeof(struct mita_string) + (size_t)len + 1);
    s->len = len;
    if (len > 0) {
        memcpy(s->data, data, (size_t)len);
    }
    s->data[len] = '\0';
    return make_tagged(tag, (int64_t)(intptr_t)s);
}

mita_value mita_string(const char *data, int64_t len) {
    return make_string(MITA_TAG_STRING, data, len);
}

mita_value mita_symbol(const char *data, int64_t len) {
    return make_string(MITA_TAG_SYMBOL, data, len);
}

mita_value mita_rest_list(mita_value *args, int64_t start, int64_t argc) {
    mita_value list = mita_nil();
    for (int64_t i = argc - 1; i >= start; i--) {
        list = mita_cons(args[i], list);
    }
    return list;
}

mita_value mita_cons(mita_value car, mita_value cdr) {
    struct mita_cons *c = (struct mita_cons *)xmalloc(sizeof(struct mita_cons));
    c->car = car;
    c->cdr = cdr;
    return make_tagged(MITA_TAG_CONS, (int64_t)(intptr_t)c);
}

mita_value mita_car(mita_value v) {
    if (v.tag != MITA_TAG_CONS) {
        return mita_nil();
    }
    return ((struct mita_cons *)(intptr_t)v.payload)->car;
}

mita_value mita_cdr(mita_value v) {
    if (v.tag != MITA_TAG_CONS) {
        return mita_nil();
    }
    return ((struct mita_cons *)(intptr_t)v.payload)->cdr;
}

static int64_t as_number(mita_value v, const char *op) {
    if (v.tag != MITA_TAG_INT) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected number, got tag %lld",
                 op, (long long)v.tag);
        mita_panic(msg);
    }
    return v.payload;
}

mita_value mita_add(mita_value a, mita_value b) {
    return mita_int(as_number(a, "add") + as_number(b, "add"));
}

mita_value mita_sub(mita_value a, mita_value b) {
    return mita_int(as_number(a, "sub") - as_number(b, "sub"));
}

mita_value mita_mul(mita_value a, mita_value b) {
    return mita_int(as_number(a, "mul") * as_number(b, "mul"));
}

mita_value mita_div(mita_value a, mita_value b) {
    int64_t x = as_number(a, "div");
    int64_t y = as_number(b, "div");
    if (y == 0) {
        mita_panic("div: division by zero");
    }
    return mita_int(x / y);
}

static int string_equal(mita_value a, mita_value b) {
    struct mita_string *sa = (struct mita_string *)(intptr_t)a.payload;
    struct mita_string *sb = (struct mita_string *)(intptr_t)b.payload;
    return sa->len == sb->len && memcmp(sa->data, sb->data, (size_t)sa->len) == 0;
}

/* Structural equality, matching the VM's shato. */
static int mita_equal(mita_value a, mita_value b) {
    if (a.tag != b.tag) {
        return 0;
    }
    switch (a.tag) {
    case MITA_TAG_NIL:
        return 1;
    case MITA_TAG_BOOL:
    case MITA_TAG_INT:
        return a.payload == b.payload;
    case MITA_TAG_STRING:
    case MITA_TAG_SYMBOL:
        return string_equal(a, b);
    case MITA_TAG_CONS: {
        struct mita_cons *ca = (struct mita_cons *)(intptr_t)a.payload;
        struct mita_cons *cb = (struct mita_cons *)(intptr_t)b.payload;
        return mita_equal(ca->car, cb->car) && mita_equal(ca->cdr, cb->cdr);
    }
    default:
        return 0;
    }
}

mita_value mita_eq(mita_value a, mita_value b) {
    return mita_bool(mita_equal(a, b));
}

mita_value mita_ne(mita_value a, mita_value b) {
    return mita_bool(!mita_equal(a, b));
}

mita_value mita_lt(mita_value a, mita_value b) {
    return mita_bool(as_number(a, "lt") < as_number(b, "lt"));
}

mita_value mita_gt(mita_value a, mita_value b) {
    return mita_bool(as_number(a, "gt") > as_number(b, "gt"));
}

mita_value mita_le(mita_value a, mita_value b) {
    return mita_bool(as_number(a, "le") <= as_number(b, "le"));
}

mita_value mita_ge(mita_value a, mita_value b) {
    return mita_bool(as_number(a, "ge") >= as_number(b, "ge"));
}

int64_t mita_truthy(mita_value v) {
    return (v.tag == MITA_TAG_BOOL && v.payload == 1) ? 1 : 0;
}

int64_t mita_cell_new(mita_value value) {
    struct mita_cell *cell = (struct mita_cell *)xmalloc(sizeof(struct mita_cell));
    cell->value = value;
    return (int64_t)(intptr_t)cell;
}

mita_value mita_cell_get(int64_t cell) {
    return ((struct mita_cell *)(intptr_t)cell)->value;
}

mita_value mita_cell_set(int64_t cell, mita_value value) {
    ((struct mita_cell *)(intptr_t)cell)->value = value;
    return value;
}

mita_value mita_make_closure(void *fn, int64_t arity, int64_t variadic) {
    return mita_make_closure_env(fn, arity, variadic, 0, 0);
}

mita_value mita_make_closure_env(void *fn, int64_t arity, int64_t variadic,
                                 void *env, int64_t env_len) {
    struct mita_closure *c = (struct mita_closure *)xmalloc(sizeof(struct mita_closure));
    c->fn = (mita_fn)fn;
    c->arity = arity;
    c->variadic = variadic;
    c->env = env;
    c->env_len = env_len;
    return make_tagged(MITA_TAG_CLOSURE, (int64_t)(intptr_t)c);
}

void *mita_env_alloc(int64_t len) {
    return xmalloc(sizeof(int64_t) * (size_t)len);
}

void *mita_env_set(void *env, int64_t index, int64_t cell) {
    ((int64_t *)env)[index] = cell;
    return env;
}

int64_t mita_env_cell(void *env, int64_t index) {
    return ((int64_t *)env)[index];
}

mita_value mita_call(mita_value fn, mita_value *args, int64_t argc) {
    if (fn.tag != MITA_TAG_CLOSURE) {
        mita_panic("call: expected closure");
    }
    struct mita_closure *c = (struct mita_closure *)(intptr_t)fn.payload;
    if (c->variadic ? argc < c->arity : c->arity != argc) {
        mita_panic("call: arity mismatch");
    }
    return c->fn(c->env, args, argc);
}

static const struct mita_string *text_value(mita_value value, const char *what);

static int64_t as_fd(mita_value value, const char *what) {
    if (value.tag != MITA_TAG_INT) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected fd", what);
        mita_panic(msg);
    }
    return value.payload;
}

static const char *port_text(mita_value value, char *buffer, size_t size) {
    if (value.tag == MITA_TAG_INT) {
        snprintf(buffer, size, "%lld", (long long)value.payload);
        return buffer;
    }
    const struct mita_string *text = text_value(value, "port");
    snprintf(buffer, size, "%s", text->data);
    return buffer;
}

static int tcp_socket(const char *host, const char *port, int passive) {
    struct addrinfo hints;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_flags = passive ? AI_PASSIVE : 0;
    struct addrinfo *result = 0;
    if (getaddrinfo(host, port, &hints, &result) != 0) {
        return -1;
    }
    int fd = -1;
    for (struct addrinfo *it = result; it; it = it->ai_next) {
        fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (fd < 0) {
            continue;
        }
        int one = 1;
        setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
        if (passive) {
            if (bind(fd, it->ai_addr, it->ai_addrlen) == 0 && listen(fd, 128) == 0) {
                break;
            }
        } else if (connect(fd, it->ai_addr, it->ai_addrlen) == 0) {
            break;
        }
        close(fd);
        fd = -1;
    }
    freeaddrinfo(result);
    return fd;
}

mita_value mita_sys_listen(mita_value port, mita_value host) {
    char port_buffer[32];
    const char *port_str = port_text(port, port_buffer, sizeof(port_buffer));
    const char *host_str = "0.0.0.0";
    if (host.tag == MITA_TAG_STRING || host.tag == MITA_TAG_SYMBOL) {
        host_str = text_value(host, "sys_listen")->data;
    }
    return mita_int(tcp_socket(host_str, port_str, 1));
}

mita_value mita_sys_connect(mita_value host, mita_value port) {
    char port_buffer[32];
    const char *host_str = text_value(host, "sys_connect")->data;
    const char *port_str = port_text(port, port_buffer, sizeof(port_buffer));
    return mita_int(tcp_socket(host_str, port_str, 0));
}

mita_value mita_sys_accept(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_accept");
    int client = accept((int)raw, 0, 0);
    return mita_int(client);
}

mita_value mita_sys_read(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_read");
    char buffer[65536];
    ssize_t n = read((int)raw, buffer, sizeof(buffer));
    if (n <= 0) {
        return mita_nil();
    }
    return mita_string(buffer, (int64_t)n);
}

mita_value mita_sys_write(mita_value fd, mita_value data) {
    int64_t raw = as_fd(fd, "sys_write");
    const struct mita_string *text = text_value(data, "sys_write");
    size_t sent = 0;
    while (sent < (size_t)text->len) {
        ssize_t n = write((int)raw, text->data + sent, (size_t)text->len - sent);
        if (n <= 0) {
            return mita_int(-1);
        }
        sent += (size_t)n;
    }
    return mita_int((int64_t)sent);
}

mita_value mita_sys_close(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_close");
    return mita_int(close((int)raw));
}

mita_value mita_sys_peer_addr(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_peer_addr");
    struct sockaddr_storage addr;
    socklen_t len = sizeof(addr);
    if (getpeername((int)raw, (struct sockaddr *)&addr, &len) != 0) {
        return mita_string("?", 1);
    }
    char host[NI_MAXHOST];
    if (getnameinfo((struct sockaddr *)&addr, len, host, sizeof(host), 0, 0,
                    NI_NUMERICHOST) != 0) {
        return mita_string("?", 1);
    }
    return mita_string(host, (int64_t)strlen(host));
}

#define MITA_FFI_CACHE 32

struct ffi_handle {
    char *path;
    void *handle;
};

static struct ffi_handle ffi_cache[MITA_FFI_CACHE];
static int ffi_cache_len = 0;

static void *ffi_open(const char *path, const char *name) {
    for (int i = 0; i < ffi_cache_len; i++) {
        if (strcmp(ffi_cache[i].path, path) == 0) {
            return ffi_cache[i].handle;
        }
    }
    void *handle = dlopen(path, RTLD_LAZY | RTLD_LOCAL);
    if (!handle) {
        char msg[512];
        snprintf(msg, sizeof(msg), "mite: cannot load '%s': %s", path, dlerror());
        mita_panic(msg);
    }
    if (ffi_cache_len < MITA_FFI_CACHE) {
        ffi_cache[ffi_cache_len].path = strdup(path);
        ffi_cache[ffi_cache_len].handle = handle;
        ffi_cache_len++;
    }
    (void)name;
    return handle;
}

static const char *ffi_string(mita_value value, const char *what) {
    if (value.tag != MITA_TAG_STRING && value.tag != MITA_TAG_SYMBOL) {
        char msg[256];
        snprintf(msg, sizeof(msg), "mite: %s must be a string", what);
        mita_panic(msg);
    }
    return ((const struct mita_string *)(intptr_t)value.payload)->data;
}

static int64_t ffi_int_arg(mita_value value) {
    if (value.tag != MITA_TAG_INT) {
        mita_panic("mite: expected an integer argument");
    }
    return value.payload;
}

static void *ffi_symbol(mita_value lib, mita_value name) {
    const char *path = ffi_string(lib, "library path");
    const char *symbol_name = ffi_string(name, "function name");
    void *handle = ffi_open(path, symbol_name);
    void *symbol = dlsym(handle, symbol_name);
    if (!symbol) {
        char msg[512];
        snprintf(msg, sizeof(msg), "mite: symbol not found '%s': %s", symbol_name, dlerror());
        mita_panic(msg);
    }
    return symbol;
}

static mita_value ffi_call(mita_value lib, mita_value name, mita_value *args,
                           int64_t argc, int string_result) {
    if (argc < 0 || argc > 2) {
        mita_panic("mite: expected 0-2 C arguments");
    }
    void *symbol = ffi_symbol(lib, name);
    int64_t ints[2] = {0, 0};
    const char *strings[2] = {0, 0};
    for (int64_t i = 0; i < argc; i++) {
        if (args[i].tag == MITA_TAG_INT) {
            ints[i] = args[i].payload;
        } else {
            strings[i] = ffi_string(args[i], "argument");
        }
    }

    if (string_result) {
        const char *result = 0;
        if (argc == 0) {
            result = ((const char *(*)(void))symbol)();
        } else if (argc == 1) {
            if (strings[0]) {
                result = ((const char *(*)(const char *))symbol)(strings[0]);
            } else {
                result = ((const char *(*)(int64_t))symbol)(ints[0]);
            }
        } else {
            if (strings[0] && strings[1]) {
                result = ((const char *(*)(const char *, const char *))symbol)(strings[0], strings[1]);
            } else if (strings[0]) {
                result = ((const char *(*)(const char *, int64_t))symbol)(strings[0], ints[1]);
            } else if (strings[1]) {
                result = ((const char *(*)(int64_t, const char *))symbol)(ints[0], strings[1]);
            } else {
                result = ((const char *(*)(int64_t, int64_t))symbol)(ints[0], ints[1]);
            }
        }
        if (!result) {
            return mita_nil();
        }
        return mita_string(result, (int64_t)strlen(result));
    }

    int64_t result = 0;
    if (argc == 0) {
        result = ((int64_t (*)(void))symbol)();
    } else if (argc == 1) {
        if (strings[0]) {
            result = ((int64_t (*)(const char *))symbol)(strings[0]);
        } else {
            result = ((int64_t (*)(int64_t))symbol)(ints[0]);
        }
    } else {
        if (strings[0] && strings[1]) {
            result = ((int64_t (*)(const char *, const char *))symbol)(strings[0], strings[1]);
        } else if (strings[0]) {
            result = ((int64_t (*)(const char *, int64_t))symbol)(strings[0], ints[1]);
        } else if (strings[1]) {
            result = ((int64_t (*)(int64_t, const char *))symbol)(ints[0], strings[1]);
        } else {
            result = ((int64_t (*)(int64_t, int64_t))symbol)(ints[0], ints[1]);
        }
    }
    return mita_int(result);
}

mita_value mita_ffi_int(mita_value lib, mita_value name, mita_value *args,
                        int64_t argc) {
    return ffi_call(lib, name, args, argc, 0);
}

mita_value mita_ffi_str(mita_value lib, mita_value name, mita_value *args,
                        int64_t argc) {
    return ffi_call(lib, name, args, argc, 1);
}

static void print_string(const struct mita_string *s) {
    fwrite(s->data, 1, (size_t)s->len, stdout);
}

static const struct mita_string *text_value(mita_value value, const char *what) {
    if (value.tag != MITA_TAG_STRING && value.tag != MITA_TAG_SYMBOL) {
        char msg[256];
        snprintf(msg, sizeof(msg), "%s: expected string, got tag %lld", what,
                 (long long)value.tag);
        mita_panic(msg);
    }
    return (const struct mita_string *)(intptr_t)value.payload;
}

static int64_t text_chars(const struct mita_string *text) {
    int64_t count = 0;
    for (int64_t i = 0; i < text->len; i++) {
        if (((unsigned char)text->data[i] & 0xC0) != 0x80) {
            count++;
        }
    }
    return count;
}

static size_t text_byte_index(const struct mita_string *text, int64_t index) {
    if (index <= 0) {
        return 0;
    }
    int64_t seen = 0;
    for (size_t i = 0; i < (size_t)text->len; i++) {
        if (((unsigned char)text->data[i] & 0xC0) != 0x80) {
            if (seen == index) {
                return i;
            }
            seen++;
        }
    }
    return (size_t)text->len;
}

mita_value mita_string_length_chars(mita_value value) {
    const struct mita_string *text = text_value(value, "string_length");
    return mita_int(text_chars(text));
}

static mita_value substring_impl(mita_value value, mita_value start, int64_t end,
                                 int has_end) {
    const struct mita_string *text = text_value(value, "substring");
    if (start.tag != MITA_TAG_INT) {
        mita_panic("substring: expected integer start");
    }
    int64_t count = text_chars(text);
    int64_t begin = start.payload;
    int64_t finish = has_end ? end : count;
    if (begin < 0 || finish < begin || finish > count) {
        mita_panic("substring: range out of bounds");
    }
    size_t begin_byte = text_byte_index(text, begin);
    size_t end_byte = text_byte_index(text, finish);
    return mita_string(text->data + begin_byte, (int64_t)(end_byte - begin_byte));
}

mita_value mita_substring2(mita_value value, mita_value start) {
    return substring_impl(value, start, 0, 0);
}

mita_value mita_substring3(mita_value value, mita_value start, mita_value end) {
    if (end.tag != MITA_TAG_INT) {
        mita_panic("substring: expected integer end");
    }
    return substring_impl(value, start, end.payload, 1);
}

mita_value mita_string_eq(mita_value *args, int64_t argc) {
    if (argc < 2) {
        mita_panic("string=?: expected at least 2 arguments");
    }
    for (int64_t i = 0; i < argc; i++) {
        text_value(args[i], "string=?");
    }
    for (int64_t i = 1; i < argc; i++) {
        if (!mita_truthy(mita_eq(args[0], args[i]))) {
            return mita_bool(0);
        }
    }
    return mita_bool(1);
}

mita_value mita_string_to_symbol(mita_value value) {
    const struct mita_string *text = text_value(value, "string->symbol");
    (void)text;
    return make_tagged(MITA_TAG_SYMBOL, value.payload);
}

mita_value mita_symbol_to_string(mita_value value) {
    if (value.tag != MITA_TAG_SYMBOL) {
        mita_panic("symbol->string: expected symbol");
    }
    return make_tagged(MITA_TAG_STRING, value.payload);
}

mita_value mita_number_to_string(mita_value value) {
    if (value.tag != MITA_TAG_INT) {
        mita_panic("number->string: expected number");
    }
    char buffer[32];
    int len = snprintf(buffer, sizeof(buffer), "%lld", (long long)value.payload);
    return mita_string(buffer, len);
}

static void print_value(mita_value v, int display);
static void print_cons_body(const struct mita_cons *c, int display);

/* Matches Value's Display in src/vm/value.rs. `display` leaves strings
 * unquoted; write/print mode quotes them. */
static void print_value(mita_value v, int display) {
    switch (v.tag) {
    case MITA_TAG_NIL:
        fputs("nil", stdout);
        break;
    case MITA_TAG_BOOL:
        fputs(v.payload ? "da" : "nye", stdout);
        break;
    case MITA_TAG_INT:
        printf("%lld", (long long)v.payload);
        break;
    case MITA_TAG_STRING:
        if (!display) {
            putchar('"');
        }
        print_string((const struct mita_string *)(intptr_t)v.payload);
        if (!display) {
            putchar('"');
        }
        break;
    case MITA_TAG_SYMBOL:
        print_string((const struct mita_string *)(intptr_t)v.payload);
        break;
    case MITA_TAG_CONS: {
        const struct mita_cons *c = (const struct mita_cons *)(intptr_t)v.payload;
        putchar('(');
        print_cons_body(c, display);
        putchar(')');
        break;
    }
    case MITA_TAG_CLOSURE:
        fputs("<closure>", stdout);
        break;
    default:
        fputs("<unknown>", stdout);
        break;
    }
}

static void print_cons_body(const struct mita_cons *c, int display) {
    print_value(c->car, display);
    mita_value cdr = c->cdr;
    if (cdr.tag == MITA_TAG_NIL) {
        return;
    }
    if (cdr.tag == MITA_TAG_CONS) {
        putchar(' ');
        print_cons_body((const struct mita_cons *)(intptr_t)cdr.payload, display);
    } else {
        fputs(" . ", stdout);
        print_value(cdr, display);
    }
}

mita_value mita_print_value(mita_value v) {
    print_value(v, 0);
    putchar('\n');
    return mita_nil();
}

mita_value mita_print(mita_value *args, int64_t argc) {
    for (int64_t i = 0; i < argc; i++) {
        if (i > 0) {
            putchar(' ');
        }
        print_value(args[i], 0);
    }
    putchar('\n');
    return mita_nil();
}

mita_value mita_display(mita_value *args, int64_t argc) {
    for (int64_t i = 0; i < argc; i++) {
        if (i > 0) {
            putchar(' ');
        }
        print_value(args[i], 1);
    }
    fflush(stdout);
    return mita_nil();
}

mita_value mita_write(mita_value *args, int64_t argc) {
    for (int64_t i = 0; i < argc; i++) {
        if (i > 0) {
            putchar(' ');
        }
        print_value(args[i], 0);
    }
    fflush(stdout);
    return mita_nil();
}

/* ===== syscall / process primitives ===== */

mita_value mita_syscall(mita_value nr, mita_value a1, mita_value a2,
                        mita_value a3, mita_value a4, mita_value a5,
                        mita_value a6) {
    long result = syscall(
        (long)as_number(nr, "syscall"),
        (long)as_number(a1, "syscall"),
        (long)as_number(a2, "syscall"),
        (long)as_number(a3, "syscall"),
        (long)as_number(a4, "syscall"),
        (long)as_number(a5, "syscall"),
        (long)as_number(a6, "syscall"));
    return mita_int((int64_t)result);
}

mita_value mita_getpid(void) {
    return mita_int((int64_t)syscall(SYS_getpid));
}

mita_value mita_getppid(void) {
    return mita_int((int64_t)syscall(SYS_getppid));
}

mita_value mita_getuid(void) {
    return mita_int((int64_t)syscall(SYS_getuid));
}

mita_value mita_geteuid(void) {
    return mita_int((int64_t)syscall(SYS_geteuid));
}

mita_value mita_getgid(void) {
    return mita_int((int64_t)syscall(SYS_getgid));
}

mita_value mita_getegid(void) {
    return mita_int((int64_t)syscall(SYS_getegid));
}

mita_value mita_kill(mita_value pid, mita_value sig) {
    long result = syscall(SYS_kill, (long)as_number(pid, "kill"),
                          (long)as_number(sig, "kill"));
    if (result != 0) {
        mita_panic("kill failed");
    }
    return mita_nil();
}

mita_value mita_raise(mita_value sig) {
    long pid = syscall(SYS_getpid);
    long tid = syscall(SYS_gettid);
    long result = syscall(SYS_tgkill, pid, tid, (long)as_number(sig, "raise"));
    if (result != 0) {
        mita_panic("raise failed");
    }
    return mita_nil();
}

mita_value mita_sys_exit(mita_value code) {
    _exit((int)as_number(code, "sys_exit"));
}

/* ===== signal handlers (B: async callback into compiled MITA) ===== */

static mita_value signal_handlers[NSIG];

typedef int (*libc_sigaction_fn)(int, const struct sigaction *, struct sigaction *);

static libc_sigaction_fn libc_sigaction(void) {
    static libc_sigaction_fn fn;
    if (fn == NULL) {
        fn = (libc_sigaction_fn)dlsym(RTLD_NEXT, "sigaction");
        if (fn == NULL) {
            mita_panic("cannot resolve libc sigaction");
        }
    }
    return fn;
}

static void signal_trampoline(int sig) {
    if (sig < 0 || sig >= NSIG) {
        return;
    }
    mita_value handler = signal_handlers[sig];
    if (handler.tag != MITA_TAG_CLOSURE) {
        return;
    }
    struct mita_closure *closure =
        (struct mita_closure *)(intptr_t)handler.payload;
    mita_value arg = mita_int((int64_t)sig);
    mita_call(handler, closure->arity > 0 ? &arg : NULL,
              closure->arity > 0 ? 1 : 0);
}

mita_value mita_sigaction(mita_value sig, mita_value handler, mita_value flags) {
    int signo = (int)as_number(sig, "sigaction");
    if (signo <= 0 || signo >= NSIG) {
        mita_panic("sigaction: invalid signal number");
    }

    sigset_t block_set;
    sigset_t old_set;
    sigemptyset(&block_set);
    sigaddset(&block_set, signo);
    if (sigprocmask(SIG_BLOCK, &block_set, &old_set) != 0) {
        mita_panic("sigaction: sigprocmask failed");
    }

    struct sigaction action;
    memset(&action, 0, sizeof(action));
    sigemptyset(&action.sa_mask);
    action.sa_flags = (int)as_number(flags, "sigaction");

    mita_value stored = mita_nil();
    if (handler.tag == MITA_TAG_NIL) {
        action.sa_handler = SIG_DFL;
    } else if (handler.tag == MITA_TAG_BOOL && handler.payload == 0) {
        action.sa_handler = SIG_IGN;
    } else if (handler.tag == MITA_TAG_CLOSURE) {
        struct mita_closure *closure =
            (struct mita_closure *)(intptr_t)handler.payload;
        if (closure->arity > 1) {
            mita_panic("sigaction: handler must take 0 or 1 arguments");
        }
        action.sa_handler = signal_trampoline;
        stored = handler;
    } else {
        mita_panic("sigaction: unsupported handler");
    }

    if (libc_sigaction()(signo, &action, NULL) != 0) {
        sigprocmask(SIG_SETMASK, &old_set, NULL);
        mita_panic("sigaction failed");
    }
    signal_handlers[signo] = stored;
    sigprocmask(SIG_SETMASK, &old_set, NULL);
    return mita_nil();
}
