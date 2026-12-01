/*
 * Native runtime for the MITA MLIR backend.
 *
 * Value representation and behavior mirror the bytecode VM (see
 * src/vm/value.rs and src/vm/builtins.rs). Allocation is via malloc and is
 * never freed; the MVP accepts leaks (no GC). Fatal conditions — allocation
 * failure, type errors, division by zero, arity mismatch — call mita_panic
 * and abort, matching the VM's panic behavior.
 */

#define _GNU_SOURCE
#include "mita_runtime.h"

#ifndef MITA_ESP_IDF
#include <dlfcn.h>
#include <signal.h>
#endif
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#ifndef MITA_ESP_IDF
#include <sys/syscall.h>
#include <sys/socket.h>
#include <netdb.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <unistd.h>
#endif
#include <errno.h>
#include <time.h>
#include <setjmp.h>
#include <stdint.h>

struct mita_vector {
    int64_t len;
    mita_value items[];
};

struct mita_bytes {
    int64_t len;
    uint8_t data[];
};

struct mita_hash_entry {
    mita_value key;
    mita_value value;
};

struct mita_hash {
    int64_t len;
    int64_t cap;
    struct mita_hash_entry *entries;
};

struct mita_struct {
    mita_value name;
    int64_t len;
    mita_value fields[];
};

enum {
    MITA_PORT_OUTPUT_STRING = 1,
    MITA_PORT_INPUT_STRING = 2,
    MITA_PORT_OUTPUT_FILE = 3,
};

struct mita_port {
    int kind;
    int open;
    char *data;
    size_t len;
    size_t cap;
    size_t pos;
    FILE *file;
};

static FILE *mita_print_stream;

enum {
    MITA_GC_STRING = 1,
    MITA_GC_CONS = 2,
    MITA_GC_CLOSURE = 3,
    MITA_GC_CELL = 4,
    MITA_GC_ENV = 5,
    MITA_GC_VECTOR = 6,
    MITA_GC_BYTES = 7,
    MITA_GC_HASH = 8,
    MITA_GC_STRUCT = 9,
    MITA_GC_PORT = 10,
};

struct mita_gc_header {
    struct mita_gc_header *next;
    size_t size;
    int kind;
    int mark;
    int64_t len;
};

static struct mita_gc_header *mita_gc_objects = 0;
static int64_t mita_gc_live = 0;
static uintptr_t mita_stack_bottom = 0;
static mita_value mita_handler_value;

__attribute__((constructor)) static void mita_gc_init(void) {
    mita_stack_bottom = (uintptr_t)__builtin_frame_address(0);
    mita_print_stream = stdout;
}

static void *gc_alloc(size_t size, int kind, int64_t len) {
    struct mita_gc_header *header =
        (struct mita_gc_header *)malloc(sizeof(struct mita_gc_header) + size);
    if (!header) {
        fprintf(stderr, "mita: out of memory\n");
        abort();
    }
    header->next = mita_gc_objects;
    header->size = size;
    header->kind = kind;
    header->mark = 0;
    header->len = len;
    mita_gc_objects = header;
    mita_gc_live++;
    return (void *)(header + 1);
}

static struct mita_gc_header **gc_sorted = 0;
static int64_t gc_sorted_count = 0;

static int gc_compare(const void *a, const void *b) {
    uintptr_t left = (uintptr_t)(*(struct mita_gc_header **)a + 1);
    uintptr_t right = (uintptr_t)(*(struct mita_gc_header **)b + 1);
    return (left > right) - (left < right);
}

static struct mita_gc_header *gc_find(uintptr_t address) {
    int64_t low = 0;
    int64_t high = gc_sorted_count - 1;
    while (low <= high) {
        int64_t mid = low + (high - low) / 2;
        uintptr_t candidate = (uintptr_t)(gc_sorted[mid] + 1);
        if (candidate == address) {
            return gc_sorted[mid];
        }
        if (candidate < address) {
            low = mid + 1;
        } else {
            high = mid - 1;
        }
    }
    return 0;
}

struct gc_worklist {
    struct mita_gc_header **items;
    int64_t count;
    int64_t capacity;
};

static void gc_push(struct gc_worklist *work, struct mita_gc_header *object) {
    if (object->mark) {
        return;
    }
    object->mark = 1;
    if (work->count == work->capacity) {
        work->capacity = work->capacity ? work->capacity * 2 : 256;
        work->items = (struct mita_gc_header **)realloc(
            work->items, sizeof(struct mita_gc_header *) * (size_t)work->capacity);
    }
    work->items[work->count++] = object;
}

static void gc_mark_address(uintptr_t address, struct gc_worklist *work) {
    if (address == 0) {
        return;
    }
    struct mita_gc_header *object = gc_find(address);
    if (object) {
        gc_push(work, object);
    }
}

static void gc_mark_value_work(mita_value value, struct gc_worklist *work) {
    if (value.tag == MITA_TAG_STRING || value.tag == MITA_TAG_SYMBOL ||
        value.tag == MITA_TAG_CONS || value.tag == MITA_TAG_CLOSURE) {
        gc_mark_address((uintptr_t)value.payload, work);
    }
}

mita_value mita_gc_collect(void) {
    gc_sorted_count = 0;
    for (struct mita_gc_header *it = mita_gc_objects; it; it = it->next) {
        it->mark = 0;
        gc_sorted_count++;
    }
    if (gc_sorted_count == 0) {
        return mita_int(0);
    }
    gc_sorted = (struct mita_gc_header **)malloc(
        sizeof(struct mita_gc_header *) * (size_t)gc_sorted_count);
    int64_t index = 0;
    for (struct mita_gc_header *it = mita_gc_objects; it; it = it->next) {
        gc_sorted[index++] = it;
    }
    qsort(gc_sorted, (size_t)gc_sorted_count, sizeof(struct mita_gc_header *),
          gc_compare);

    struct gc_worklist work = {0, 0, 0};
    jmp_buf registers;
    setjmp(registers);
    uintptr_t *words = (uintptr_t *)&registers;
    for (size_t i = 0; i < sizeof(registers) / (sizeof(uintptr_t)); i++) {
        gc_mark_address(words[i], &work);
    }
    uintptr_t stack_now = (uintptr_t)__builtin_frame_address(0);
    uintptr_t low = stack_now < mita_stack_bottom ? stack_now : mita_stack_bottom;
    uintptr_t high = stack_now < mita_stack_bottom ? mita_stack_bottom : stack_now;
    for (uintptr_t address = low; address + sizeof(uintptr_t) <= high;
         address += sizeof(uintptr_t)) {
        gc_mark_address(*(uintptr_t *)address, &work);
    }
    gc_mark_value_work(mita_handler_value, &work);

    for (int64_t i = 0; i < work.count; i++) {
        struct mita_gc_header *object = work.items[i];
        void *payload = (void *)(object + 1);
        switch (object->kind) {
        case MITA_GC_CONS: {
            struct mita_cons *cons = (struct mita_cons *)payload;
            gc_mark_value_work(cons->car, &work);
            gc_mark_value_work(cons->cdr, &work);
            break;
        }
        case MITA_GC_CELL: {
            struct mita_cell *cell = (struct mita_cell *)payload;
            gc_mark_value_work(cell->value, &work);
            break;
        }
        case MITA_GC_CLOSURE: {
            struct mita_closure *closure = (struct mita_closure *)payload;
            gc_mark_address((uintptr_t)closure->env, &work);
            break;
        }
        case MITA_GC_ENV: {
            int64_t *cells = (int64_t *)payload;
            for (int64_t j = 0; j < object->len; j++) {
                gc_mark_address((uintptr_t)cells[j], &work);
            }
            break;
        }
        case MITA_GC_VECTOR: {
            struct mita_vector *vector = (struct mita_vector *)payload;
            for (int64_t j = 0; j < vector->len; j++) {
                gc_mark_value_work(vector->items[j], &work);
            }
            break;
        }
        case MITA_GC_HASH: {
            struct mita_hash *hash = (struct mita_hash *)payload;
            for (int64_t j = 0; j < hash->len; j++) {
                gc_mark_value_work(hash->entries[j].key, &work);
                gc_mark_value_work(hash->entries[j].value, &work);
            }
            break;
        }
        case MITA_GC_STRUCT: {
            struct mita_struct *record = (struct mita_struct *)payload;
            gc_mark_value_work(record->name, &work);
            for (int64_t j = 0; j < record->len; j++) {
                gc_mark_value_work(record->fields[j], &work);
            }
            break;
        }
        default:
            break;
        }
    }

    int64_t collected = 0;
    struct mita_gc_header **link = &mita_gc_objects;
    while (*link) {
        struct mita_gc_header *object = *link;
        if (object->mark) {
            object->mark = 0;
            link = &object->next;
        } else {
            *link = object->next;
            free(object);
            mita_gc_live--;
            collected++;
        }
    }
    free(work.items);
    free(gc_sorted);
    gc_sorted = 0;
    gc_sorted_count = 0;
    return mita_int(collected);
}

mita_value mita_gc_count(void) {
    return mita_int(mita_gc_live);
}

#ifndef NSIG
#define NSIG 65
#endif

static mita_value make_tagged(int64_t tag, int64_t payload) {
    mita_value v;
    v.tag = tag;
    v.payload = payload;
    return v;
}

#define MITA_MAX_HANDLERS 32
static jmp_buf mita_handlers[MITA_MAX_HANDLERS];
static int mita_handler_depth = 0;

static void print_value(mita_value v, int display);
static const struct mita_string *text_value(mita_value value, const char *what);

static mita_value error_value(const char *kind, const char *message) {
    return mita_cons(
        mita_symbol("error", 5),
        mita_cons(mita_symbol(kind, (int64_t)strlen(kind)),
                  mita_cons(mita_string(message, (int64_t)strlen(message)),
                            mita_nil())));
}

_Noreturn void mita_panic(const char *msg) {
    if (mita_handler_depth > 0) {
        mita_handler_value = error_value("runtime", msg);
        longjmp(mita_handlers[mita_handler_depth - 1], 1);
    }
    fprintf(stderr, "mita: %s\n", msg);
    abort();
}

mita_value mita_throw(mita_value value) {
    if (mita_handler_depth > 0) {
        mita_handler_value = value;
        longjmp(mita_handlers[mita_handler_depth - 1], 1);
    }
    fprintf(stderr, "mita: uncaught raise: ");
    print_value(value, 0);
    putchar('\n');
    fflush(stderr);
    abort();
}

mita_value mita_guard(mita_value handler, mita_value body) {
    if (mita_handler_depth >= MITA_MAX_HANDLERS) {
        mita_panic("guard nesting too deep");
    }
    int slot = mita_handler_depth++;
    if (setjmp(mita_handlers[slot]) == 0) {
        mita_value result = mita_call(body, 0, 0);
        mita_handler_depth--;
        return result;
    }
    mita_value error = mita_handler_value;
    mita_handler_depth--;
    return mita_call(handler, &error, 1);
}

mita_value mita_unwind_protect(mita_value body, mita_value cleanup) {
    if (mita_handler_depth >= MITA_MAX_HANDLERS) {
        mita_panic("guard nesting too deep");
    }
    int slot = mita_handler_depth++;
    int failed = 0;
    mita_value result;
    if (setjmp(mita_handlers[slot]) == 0) {
        result = mita_call(body, 0, 0);
        mita_handler_depth--;
    } else {
        failed = 1;
        result = mita_handler_value;
        mita_handler_depth--;
    }
    mita_call(cleanup, 0, 0);
    if (failed) {
        mita_throw(result);
    }
    return result;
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

mita_value mita_float(double v) {
    int64_t bits;
    memcpy(&bits, &v, sizeof(bits));
    return make_tagged(MITA_TAG_FLOAT, bits);
}

mita_value mita_char(int64_t codepoint) {
    return make_tagged(MITA_TAG_CHAR, codepoint);
}

static mita_value make_string(int64_t tag, const char *data, int64_t len) {
    if (len < 0) {
        len = (int64_t)strlen(data);
    }
    struct mita_string *s = (struct mita_string *)gc_alloc(sizeof(struct mita_string) + (size_t)len + 1, MITA_GC_STRING, len);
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
    struct mita_cons *c = (struct mita_cons *)gc_alloc(sizeof(struct mita_cons), MITA_GC_CONS, 0);
    c->car = car;
    c->cdr = cdr;
    return make_tagged(MITA_TAG_CONS, (int64_t)(intptr_t)c);
}

static int64_t as_number(mita_value v, const char *op);

mita_value mita_vector(mita_value *items, int64_t len) {
    struct mita_vector *vector = (struct mita_vector *)gc_alloc(
        sizeof(struct mita_vector) + sizeof(mita_value) * (size_t)len,
        MITA_GC_VECTOR,
        len);
    vector->len = len;
    for (int64_t i = 0; i < len; i++) {
        vector->items[i] = items[i];
    }
    return make_tagged(MITA_TAG_VECTOR, (int64_t)(intptr_t)vector);
}

mita_value mita_make_vector(mita_value len, mita_value fill) {
    int64_t count = as_number(len, "make-vector");
    if (count < 0) {
        mita_panic("make-vector: negative length");
    }
    struct mita_vector *vector = (struct mita_vector *)gc_alloc(
        sizeof(struct mita_vector) + sizeof(mita_value) * (size_t)count,
        MITA_GC_VECTOR,
        count);
    vector->len = count;
    for (int64_t i = 0; i < count; i++) {
        vector->items[i] = fill;
    }
    return make_tagged(MITA_TAG_VECTOR, (int64_t)(intptr_t)vector);
}

mita_value mita_vector_p(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_VECTOR);
}

static struct mita_vector *expect_vector(mita_value value, const char *op) {
    if (value.tag != MITA_TAG_VECTOR) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected vector, got tag %lld",
                 op, (long long)value.tag);
        mita_panic(msg);
    }
    return (struct mita_vector *)(intptr_t)value.payload;
}

mita_value mita_vector_length(mita_value value) {
    return mita_int(expect_vector(value, "vector-length")->len);
}

mita_value mita_vector_ref(mita_value value, mita_value index) {
    struct mita_vector *vector = expect_vector(value, "vector-ref");
    int64_t i = as_number(index, "vector-ref");
    if (i < 0 || i >= vector->len) {
        mita_panic("vector-ref: index out of range");
    }
    return vector->items[i];
}

mita_value mita_vector_set(mita_value value, mita_value index, mita_value item) {
    struct mita_vector *vector = expect_vector(value, "vector-set!");
    int64_t i = as_number(index, "vector-set!");
    if (i < 0 || i >= vector->len) {
        mita_panic("vector-set!: index out of range");
    }
    vector->items[i] = item;
    return item;
}

mita_value mita_vector_to_list(mita_value value) {
    struct mita_vector *vector = expect_vector(value, "vector->list");
    mita_value list = mita_nil();
    for (int64_t i = vector->len - 1; i >= 0; i--) {
        list = mita_cons(vector->items[i], list);
    }
    return list;
}

mita_value mita_list_to_vector(mita_value value) {
    int64_t len = 0;
    mita_value current = value;
    while (current.tag == MITA_TAG_CONS) {
        len++;
        current = ((struct mita_cons *)(intptr_t)current.payload)->cdr;
    }
    if (current.tag != MITA_TAG_NIL) {
        mita_panic("list->vector: expected a proper list");
    }
    struct mita_vector *vector = (struct mita_vector *)gc_alloc(
        sizeof(struct mita_vector) + sizeof(mita_value) * (size_t)len,
        MITA_GC_VECTOR,
        len);
    vector->len = len;
    current = value;
    for (int64_t i = 0; i < len; i++) {
        struct mita_cons *cons = (struct mita_cons *)(intptr_t)current.payload;
        vector->items[i] = cons->car;
        current = cons->cdr;
    }
    return make_tagged(MITA_TAG_VECTOR, (int64_t)(intptr_t)vector);
}

mita_value mita_bytes(mita_value *items, int64_t len) {
    struct mita_bytes *bytes = (struct mita_bytes *)gc_alloc(
        sizeof(struct mita_bytes) + (size_t)len,
        MITA_GC_BYTES,
        len);
    bytes->len = len;
    for (int64_t i = 0; i < len; i++) {
        int64_t value = as_number(items[i], "bytes");
        if (value < 0 || value > 255) {
            mita_panic("bytes: byte value out of range");
        }
        bytes->data[i] = (uint8_t)value;
    }
    return make_tagged(MITA_TAG_BYTES, (int64_t)(intptr_t)bytes);
}

mita_value mita_make_bytes(mita_value len, mita_value fill) {
    int64_t count = as_number(len, "make-bytes");
    int64_t value = as_number(fill, "make-bytes");
    if (count < 0 || value < 0 || value > 255) {
        mita_panic("make-bytes: invalid length or fill");
    }
    struct mita_bytes *bytes = (struct mita_bytes *)gc_alloc(
        sizeof(struct mita_bytes) + (size_t)count,
        MITA_GC_BYTES,
        count);
    bytes->len = count;
    memset(bytes->data, (int)value, (size_t)count);
    return make_tagged(MITA_TAG_BYTES, (int64_t)(intptr_t)bytes);
}

mita_value mita_bytes_p(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_BYTES);
}

static struct mita_bytes *expect_bytes(mita_value value, const char *op) {
    if (value.tag != MITA_TAG_BYTES) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected bytes, got tag %lld",
                 op, (long long)value.tag);
        mita_panic(msg);
    }
    return (struct mita_bytes *)(intptr_t)value.payload;
}

mita_value mita_bytes_length(mita_value value) {
    return mita_int(expect_bytes(value, "bytes-length")->len);
}

mita_value mita_bytes_ref(mita_value value, mita_value index) {
    struct mita_bytes *bytes = expect_bytes(value, "bytes-ref");
    int64_t i = as_number(index, "bytes-ref");
    if (i < 0 || i >= bytes->len) {
        mita_panic("bytes-ref: index out of range");
    }
    return mita_int(bytes->data[i]);
}

mita_value mita_bytes_set(mita_value value, mita_value index, mita_value byte) {
    struct mita_bytes *bytes = expect_bytes(value, "bytes-set!");
    int64_t i = as_number(index, "bytes-set!");
    int64_t b = as_number(byte, "bytes-set!");
    if (i < 0 || i >= bytes->len || b < 0 || b > 255) {
        mita_panic("bytes-set!: index or byte out of range");
    }
    bytes->data[i] = (uint8_t)b;
    return mita_int(b);
}

mita_value mita_bytes_to_list(mita_value value) {
    struct mita_bytes *bytes = expect_bytes(value, "bytes->list");
    mita_value list = mita_nil();
    for (int64_t i = bytes->len - 1; i >= 0; i--) {
        list = mita_cons(mita_int(bytes->data[i]), list);
    }
    return list;
}

mita_value mita_list_to_bytes(mita_value value) {
    int64_t len = 0;
    mita_value current = value;
    while (current.tag == MITA_TAG_CONS) {
        len++;
        current = ((struct mita_cons *)(intptr_t)current.payload)->cdr;
    }
    if (current.tag != MITA_TAG_NIL) {
        mita_panic("list->bytes: expected a proper list");
    }
    struct mita_bytes *bytes = (struct mita_bytes *)gc_alloc(
        sizeof(struct mita_bytes) + (size_t)len,
        MITA_GC_BYTES,
        len);
    bytes->len = len;
    current = value;
    for (int64_t i = 0; i < len; i++) {
        struct mita_cons *cons = (struct mita_cons *)(intptr_t)current.payload;
        int64_t item = as_number(cons->car, "list->bytes");
        if (item < 0 || item > 255) {
            mita_panic("list->bytes: byte value out of range");
        }
        bytes->data[i] = (uint8_t)item;
        current = cons->cdr;
    }
    return make_tagged(MITA_TAG_BYTES, (int64_t)(intptr_t)bytes);
}

static struct mita_port *expect_port(mita_value value, const char *op) {
    if (value.tag != MITA_TAG_PORT) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected port, got tag %lld",
                 op, (long long)value.tag);
        mita_panic(msg);
    }
    return (struct mita_port *)(intptr_t)value.payload;
}

static mita_value make_port(int kind) {
    struct mita_port *port = (struct mita_port *)gc_alloc(
        sizeof(struct mita_port), MITA_GC_PORT, 0);
    port->kind = kind;
    port->open = 1;
    port->data = 0;
    port->len = 0;
    port->cap = 0;
    port->pos = 0;
    port->file = 0;
    return make_tagged(MITA_TAG_PORT, (int64_t)(intptr_t)port);
}

mita_value mita_open_output_string(void) {
    return make_port(MITA_PORT_OUTPUT_STRING);
}

mita_value mita_open_input_string(mita_value text) {
    const struct mita_string *string = text_value(text, "open-input-string");
    mita_value result = make_port(MITA_PORT_INPUT_STRING);
    struct mita_port *port = (struct mita_port *)(intptr_t)result.payload;
    port->len = (size_t)string->len;
    port->cap = (size_t)string->len + 1;
    port->data = (char *)xmalloc(port->cap);
    memcpy(port->data, string->data, port->len);
    port->data[port->len] = '\0';
    return result;
}

mita_value mita_open_input_file(mita_value path) {
    const struct mita_string *name = text_value(path, "open-input-file");
    FILE *file = fopen(name->data, "rb");
    if (!file) {
        mita_panic("open-input-file: cannot open file");
    }
    fseek(file, 0, SEEK_END);
    long size = ftell(file);
    fseek(file, 0, SEEK_SET);
    if (size < 0) {
        fclose(file);
        mita_panic("open-input-file: cannot stat file");
    }
    mita_value result = make_port(MITA_PORT_INPUT_STRING);
    struct mita_port *port = (struct mita_port *)(intptr_t)result.payload;
    port->len = (size_t)size;
    port->cap = (size_t)size + 1;
    port->data = (char *)xmalloc(port->cap);
    if (size > 0 && fread(port->data, 1, (size_t)size, file) != (size_t)size) {
        fclose(file);
        mita_panic("open-input-file: cannot read file");
    }
    fclose(file);
    port->data[port->len] = '\0';
    return result;
}

mita_value mita_open_output_file(mita_value path) {
    const struct mita_string *name = text_value(path, "open-output-file");
    FILE *file = fopen(name->data, "wb");
    if (!file) {
        mita_panic("open-output-file: cannot open file");
    }
    mita_value result = make_port(MITA_PORT_OUTPUT_FILE);
    ((struct mita_port *)(intptr_t)result.payload)->file = file;
    return result;
}

mita_value mita_port_p(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_PORT);
}

static void port_append(struct mita_port *port, const char *data, size_t len) {
    if (!port->open) {
        mita_panic("port: port is closed");
    }
    if (port->kind == MITA_PORT_OUTPUT_FILE) {
        if (len > 0 && fwrite(data, 1, len, port->file) != len) {
            mita_panic("port: write failed");
        }
        return;
    }
    if (port->kind != MITA_PORT_OUTPUT_STRING) {
        mita_panic("port: not an output port");
    }
    if (port->len + len + 1 > port->cap) {
        size_t cap = port->cap ? port->cap : 64;
        while (cap < port->len + len + 1) {
            cap *= 2;
        }
        port->data = (char *)realloc(port->data, cap);
        if (!port->data) {
            mita_panic("port: out of memory");
        }
        port->cap = cap;
    }
    memcpy(port->data + port->len, data, len);
    port->len += len;
    port->data[port->len] = '\0';
}

static void port_write_value(struct mita_port *port, mita_value value, int display) {
    char *buffer = 0;
    size_t size = 0;
    FILE *stream = open_memstream(&buffer, &size);
    if (!stream) {
        mita_panic("port: cannot allocate output stream");
    }
    FILE *previous = mita_print_stream;
    mita_print_stream = stream;
    print_value(value, display);
    fflush(stream);
    fclose(stream);
    mita_print_stream = previous;
    port_append(port, buffer, size);
    free(buffer);
}

mita_value mita_write_to(mita_value *args, int64_t argc) {
    if (argc < 1) {
        mita_panic("write-to: expected a port");
    }
    struct mita_port *port = expect_port(args[0], "write-to");
    for (int64_t i = 1; i < argc; i++) {
        if (i > 1) {
            port_append(port, " ", 1);
        }
        port_write_value(port, args[i], 0);
    }
    return mita_nil();
}

mita_value mita_display_to(mita_value *args, int64_t argc) {
    if (argc < 1) {
        mita_panic("display-to: expected a port");
    }
    struct mita_port *port = expect_port(args[0], "display-to");
    for (int64_t i = 1; i < argc; i++) {
        if (i > 1) {
            port_append(port, " ", 1);
        }
        port_write_value(port, args[i], 1);
    }
    return mita_nil();
}

mita_value mita_write_string(mita_value port_value, mita_value text) {
    struct mita_port *port = expect_port(port_value, "write-string");
    const struct mita_string *string = text_value(text, "write-string");
    port_append(port, string->data, (size_t)string->len);
    return mita_nil();
}

mita_value mita_get_output_string(mita_value port_value) {
    struct mita_port *port = expect_port(port_value, "get-output-string");
    if (port->kind != MITA_PORT_OUTPUT_STRING) {
        mita_panic("get-output-string: expected output string port");
    }
    return mita_string(port->data ? port->data : "", (int64_t)port->len);
}

static int utf8_next(const char *data, size_t len, size_t *pos, uint32_t *out) {
    if (*pos >= len) {
        return 0;
    }
    unsigned char first = (unsigned char)data[*pos];
    if (first < 0x80) {
        *out = first;
        *pos += 1;
        return 1;
    }
    int extra = 0;
    uint32_t value = 0;
    if ((first & 0xE0) == 0xC0) {
        extra = 1;
        value = first & 0x1F;
    } else if ((first & 0xF0) == 0xE0) {
        extra = 2;
        value = first & 0x0F;
    } else if ((first & 0xF8) == 0xF0) {
        extra = 3;
        value = first & 0x07;
    } else {
        *out = first;
        *pos += 1;
        return 1;
    }
    if (*pos + (size_t)extra >= len) {
        *out = first;
        *pos += 1;
        return 1;
    }
    for (int i = 1; i <= extra; i++) {
        value = (value << 6) | ((unsigned char)data[*pos + (size_t)i] & 0x3F);
    }
    *pos += (size_t)extra + 1;
    *out = value;
    return 1;
}

mita_value mita_read_line(mita_value port_value) {
    struct mita_port *port = expect_port(port_value, "read-line");
    if (!port->open) {
        mita_panic("read-line: port is closed");
    }
    if (port->kind != MITA_PORT_INPUT_STRING) {
        mita_panic("read-line: expected input port");
    }
    if (port->pos >= port->len) {
        return mita_nil();
    }
    size_t start = port->pos;
    size_t end = start;
    while (end < port->len && port->data[end] != '\n') {
        end++;
    }
    size_t next = end < port->len ? end + 1 : end;
    if (end > start && port->data[end - 1] == '\r') {
        end--;
    }
    port->pos = next;
    return mita_string(port->data + start, (int64_t)(end - start));
}

mita_value mita_read_char(mita_value port_value) {
    struct mita_port *port = expect_port(port_value, "read-char");
    if (!port->open) {
        mita_panic("read-char: port is closed");
    }
    if (port->kind != MITA_PORT_INPUT_STRING) {
        mita_panic("read-char: expected input port");
    }
    uint32_t codepoint = 0;
    if (!utf8_next(port->data, port->len, &port->pos, &codepoint)) {
        return mita_nil();
    }
    return mita_char((int64_t)codepoint);
}

mita_value mita_close_port(mita_value port_value) {
    struct mita_port *port = expect_port(port_value, "close-port");
    if (port->open && port->kind == MITA_PORT_OUTPUT_FILE && port->file) {
        fclose(port->file);
        port->file = 0;
    }
    port->open = 0;
    return mita_nil();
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

static double as_double(mita_value v, const char *op) {
    if (v.tag == MITA_TAG_INT) {
        return (double)v.payload;
    }
    if (v.tag == MITA_TAG_FLOAT) {
        double result;
        memcpy(&result, &v.payload, sizeof(result));
        return result;
    }
    char msg[128];
    snprintf(msg, sizeof(msg), "%s: expected number, got tag %lld",
             op, (long long)v.tag);
    mita_panic(msg);
}

static int is_float_pair(mita_value a, mita_value b) {
    return a.tag == MITA_TAG_FLOAT || b.tag == MITA_TAG_FLOAT;
}

mita_value mita_add(mita_value a, mita_value b) {
    if (is_float_pair(a, b)) {
        return mita_float(as_double(a, "add") + as_double(b, "add"));
    }
    return mita_int(as_number(a, "add") + as_number(b, "add"));
}

mita_value mita_sub(mita_value a, mita_value b) {
    if (is_float_pair(a, b)) {
        return mita_float(as_double(a, "sub") - as_double(b, "sub"));
    }
    return mita_int(as_number(a, "sub") - as_number(b, "sub"));
}

mita_value mita_mul(mita_value a, mita_value b) {
    if (is_float_pair(a, b)) {
        return mita_float(as_double(a, "mul") * as_double(b, "mul"));
    }
    return mita_int(as_number(a, "mul") * as_number(b, "mul"));
}

mita_value mita_div(mita_value a, mita_value b) {
    if (is_float_pair(a, b)) {
        double y = as_double(b, "div");
        if (y == 0.0) {
            mita_panic("div: division by zero");
        }
        return mita_float(as_double(a, "div") / y);
    }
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
        if ((a.tag == MITA_TAG_INT || a.tag == MITA_TAG_FLOAT) &&
            (b.tag == MITA_TAG_INT || b.tag == MITA_TAG_FLOAT)) {
            return as_double(a, "eq") == as_double(b, "eq");
        }
        return 0;
    }
    switch (a.tag) {
    case MITA_TAG_NIL:
        return 1;
    case MITA_TAG_BOOL:
    case MITA_TAG_INT:
    case MITA_TAG_CHAR:
        return a.payload == b.payload;
    case MITA_TAG_FLOAT: {
        double x, y;
        memcpy(&x, &a.payload, sizeof(x));
        memcpy(&y, &b.payload, sizeof(y));
        return x == y;
    }
    case MITA_TAG_STRING:
    case MITA_TAG_SYMBOL:
        return string_equal(a, b);
    case MITA_TAG_CONS: {
        struct mita_cons *ca = (struct mita_cons *)(intptr_t)a.payload;
        struct mita_cons *cb = (struct mita_cons *)(intptr_t)b.payload;
        return mita_equal(ca->car, cb->car) && mita_equal(ca->cdr, cb->cdr);
    }
    case MITA_TAG_VECTOR: {
        struct mita_vector *va = (struct mita_vector *)(intptr_t)a.payload;
        struct mita_vector *vb = (struct mita_vector *)(intptr_t)b.payload;
        if (va->len != vb->len) {
            return 0;
        }
        for (int64_t i = 0; i < va->len; i++) {
            if (!mita_equal(va->items[i], vb->items[i])) {
                return 0;
            }
        }
        return 1;
    }
    case MITA_TAG_BYTES: {
        struct mita_bytes *ba = (struct mita_bytes *)(intptr_t)a.payload;
        struct mita_bytes *bb = (struct mita_bytes *)(intptr_t)b.payload;
        return ba->len == bb->len &&
               memcmp(ba->data, bb->data, (size_t)ba->len) == 0;
    }
    case MITA_TAG_HASH:
    case MITA_TAG_STRUCT:
    case MITA_TAG_PORT:
        return a.payload == b.payload;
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

static int hash_key_equal(mita_value a, mita_value b) {
    if (a.tag != b.tag) {
        return 0;
    }
    switch (a.tag) {
    case MITA_TAG_NIL:
        return 1;
    case MITA_TAG_BOOL:
    case MITA_TAG_INT:
    case MITA_TAG_CHAR:
        return a.payload == b.payload;
    case MITA_TAG_FLOAT: {
        double x, y;
        memcpy(&x, &a.payload, sizeof(x));
        memcpy(&y, &b.payload, sizeof(y));
        return x == y;
    }
    case MITA_TAG_STRING:
    case MITA_TAG_SYMBOL:
        return string_equal(a, b);
    default:
        return 0;
    }
}

static int valid_hash_key(mita_value key) {
    switch (key.tag) {
    case MITA_TAG_NIL:
    case MITA_TAG_BOOL:
    case MITA_TAG_INT:
    case MITA_TAG_FLOAT:
    case MITA_TAG_CHAR:
    case MITA_TAG_STRING:
    case MITA_TAG_SYMBOL:
        return 1;
    default:
        return 0;
    }
}

static struct mita_hash *expect_hash(mita_value value, const char *op) {
    if (value.tag != MITA_TAG_HASH) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected mitotiga, got tag %lld",
                 op, (long long)value.tag);
        mita_panic(msg);
    }
    return (struct mita_hash *)(intptr_t)value.payload;
}

mita_value mita_make_hash_table(void) {
    struct mita_hash *hash = (struct mita_hash *)gc_alloc(
        sizeof(struct mita_hash), MITA_GC_HASH, 0);
    hash->len = 0;
    hash->cap = 0;
    hash->entries = 0;
    return make_tagged(MITA_TAG_HASH, (int64_t)(intptr_t)hash);
}

mita_value mita_hash_p(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_HASH);
}

mita_value mita_hash_set(mita_value table, mita_value key, mita_value value) {
    struct mita_hash *hash = expect_hash(table, "mitotigamovo");
    if (!valid_hash_key(key)) {
        mita_panic("mitotigamovo: expected an atom key");
    }
    for (int64_t i = 0; i < hash->len; i++) {
        if (hash_key_equal(hash->entries[i].key, key)) {
            hash->entries[i].value = value;
            return value;
        }
    }
    if (hash->len == hash->cap) {
        int64_t cap = hash->cap ? hash->cap * 2 : 8;
        hash->entries = (struct mita_hash_entry *)realloc(
            hash->entries, sizeof(struct mita_hash_entry) * (size_t)cap);
        if (!hash->entries) {
            mita_panic("mitotigamovo: out of memory");
        }
        hash->cap = cap;
    }
    hash->entries[hash->len].key = key;
    hash->entries[hash->len].value = value;
    hash->len++;
    return value;
}

mita_value mita_hash_ref(mita_value table, mita_value key) {
    struct mita_hash *hash = expect_hash(table, "mitotigamito");
    for (int64_t i = 0; i < hash->len; i++) {
        if (hash_key_equal(hash->entries[i].key, key)) {
            return hash->entries[i].value;
        }
    }
    mita_panic("mitotigamito: missing key");
}

mita_value mita_hash_ref_default(mita_value table, mita_value key, mita_value fallback) {
    struct mita_hash *hash = expect_hash(table, "mitotigamito");
    for (int64_t i = 0; i < hash->len; i++) {
        if (hash_key_equal(hash->entries[i].key, key)) {
            return hash->entries[i].value;
        }
    }
    return fallback;
}

mita_value mita_hash_has_key(mita_value table, mita_value key) {
    struct mita_hash *hash = expect_hash(table, "mitotigamitosi");
    for (int64_t i = 0; i < hash->len; i++) {
        if (hash_key_equal(hash->entries[i].key, key)) {
            return mita_bool(1);
        }
    }
    return mita_bool(0);
}

mita_value mita_hash_delete(mita_value table, mita_value key) {
    struct mita_hash *hash = expect_hash(table, "mitotigaika");
    for (int64_t i = 0; i < hash->len; i++) {
        if (hash_key_equal(hash->entries[i].key, key)) {
            for (int64_t j = i + 1; j < hash->len; j++) {
                hash->entries[j - 1] = hash->entries[j];
            }
            hash->len--;
            return mita_nil();
        }
    }
    return mita_nil();
}

mita_value mita_hash_count(mita_value table) {
    return mita_int(expect_hash(table, "mitotigamani")->len);
}

mita_value mita_hash_keys(mita_value table) {
    struct mita_hash *hash = expect_hash(table, "mitotigalawa");
    mita_value list = mita_nil();
    for (int64_t i = hash->len - 1; i >= 0; i--) {
        list = mita_cons(hash->entries[i].key, list);
    }
    return list;
}

mita_value mita_hash_values(mita_value table) {
    struct mita_hash *hash = expect_hash(table, "mitotigakucha");
    mita_value list = mita_nil();
    for (int64_t i = hash->len - 1; i >= 0; i--) {
        list = mita_cons(hash->entries[i].value, list);
    }
    return list;
}

static struct mita_struct *expect_struct(mita_value value, const char *op) {
    if (value.tag != MITA_TAG_STRUCT) {
        char msg[128];
        snprintf(msg, sizeof(msg), "%s: expected struct, got tag %lld",
                 op, (long long)value.tag);
        mita_panic(msg);
    }
    return (struct mita_struct *)(intptr_t)value.payload;
}

mita_value mita_make_struct(mita_value *args, int64_t argc) {
    if (argc == 0) {
        mita_panic("make-struct: expected a name");
    }
    if (args[0].tag != MITA_TAG_SYMBOL) {
        mita_panic("make-struct: expected a symbol name");
    }
    struct mita_struct *record = (struct mita_struct *)gc_alloc(
        sizeof(struct mita_struct) + sizeof(mita_value) * (size_t)(argc - 1),
        MITA_GC_STRUCT,
        argc - 1);
    record->name = args[0];
    record->len = argc - 1;
    for (int64_t i = 1; i < argc; i++) {
        record->fields[i - 1] = args[i];
    }
    return make_tagged(MITA_TAG_STRUCT, (int64_t)(intptr_t)record);
}

mita_value mita_struct_p(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_STRUCT);
}

mita_value mita_struct_name(mita_value value) {
    return expect_struct(value, "struct-name")->name;
}

mita_value mita_struct_length(mita_value value) {
    return mita_int(expect_struct(value, "struct-length")->len);
}

mita_value mita_struct_ref(mita_value value, mita_value index) {
    struct mita_struct *record = expect_struct(value, "struct-ref");
    int64_t i = as_number(index, "struct-ref");
    if (i < 0 || i >= record->len) {
        mita_panic("struct-ref: index out of range");
    }
    return record->fields[i];
}

mita_value mita_struct_set(mita_value value, mita_value index, mita_value item) {
    struct mita_struct *record = expect_struct(value, "struct-set!");
    int64_t i = as_number(index, "struct-set!");
    if (i < 0 || i >= record->len) {
        mita_panic("struct-set!: index out of range");
    }
    record->fields[i] = item;
    return item;
}

mita_value mita_lt(mita_value a, mita_value b) {
    return mita_bool(is_float_pair(a, b) ? as_double(a, "lt") < as_double(b, "lt")
                                         : as_number(a, "lt") < as_number(b, "lt"));
}

mita_value mita_gt(mita_value a, mita_value b) {
    return mita_bool(is_float_pair(a, b) ? as_double(a, "gt") > as_double(b, "gt")
                                         : as_number(a, "gt") > as_number(b, "gt"));
}

mita_value mita_le(mita_value a, mita_value b) {
    return mita_bool(is_float_pair(a, b) ? as_double(a, "le") <= as_double(b, "le")
                                         : as_number(a, "le") <= as_number(b, "le"));
}

mita_value mita_ge(mita_value a, mita_value b) {
    return mita_bool(is_float_pair(a, b) ? as_double(a, "ge") >= as_double(b, "ge")
                                         : as_number(a, "ge") >= as_number(b, "ge"));
}

int64_t mita_truthy(mita_value v) {
    return (v.tag == MITA_TAG_BOOL && v.payload == 1) ? 1 : 0;
}

int64_t mita_cell_new(mita_value value) {
    struct mita_cell *cell = (struct mita_cell *)gc_alloc(sizeof(struct mita_cell), MITA_GC_CELL, 0);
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
    struct mita_closure *c = (struct mita_closure *)gc_alloc(sizeof(struct mita_closure), MITA_GC_CLOSURE, 0);
    c->fn = (mita_fn)fn;
    c->arity = arity;
    c->variadic = variadic;
    c->env = env;
    c->env_len = env_len;
    return make_tagged(MITA_TAG_CLOSURE, (int64_t)(intptr_t)c);
}

void *mita_env_alloc(int64_t len) {
    return gc_alloc(sizeof(int64_t) * (size_t)len, MITA_GC_ENV, len);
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

mita_value mita_read_file(mita_value path) {
    const struct mita_string *name = text_value(path, "sys_read_file");
    FILE *file = fopen(name->data, "rb");
    if (!file) {
        return mita_nil();
    }
    fseek(file, 0, SEEK_END);
    long size = ftell(file);
    fseek(file, 0, SEEK_SET);
    if (size < 0) {
        fclose(file);
        return mita_nil();
    }
    char *buffer = (char *)xmalloc((size_t)size + 1);
    size_t read = fread(buffer, 1, (size_t)size, file);
    fclose(file);
    mita_value result = mita_string(buffer, (int64_t)read);
    free(buffer);
    return result;
}

mita_value mita_file_exists(mita_value path) {
    const struct mita_string *name = text_value(path, "sys_file_exists");
    struct stat info;
    return mita_bool(stat(name->data, &info) == 0 && S_ISREG(info.st_mode));
}

mita_value mita_string_find(mita_value text, mita_value needle) {
    const struct mita_string *haystack = text_value(text, "sys_string_find");
    const struct mita_string *pattern = text_value(needle, "sys_string_find");
    const char *found = strstr(haystack->data, pattern->data);
    if (!found) {
        return mita_int(-1);
    }
    return mita_int((int64_t)(found - haystack->data));
}

static int mita_argc = 0;
static char **mita_argv = 0;

void mita_set_args(int argc, char **argv) {
    mita_argc = argc;
    mita_argv = argv;
}

mita_value mita_sys_args(void) {
    mita_value list = mita_nil();
    for (int i = mita_argc - 1; i >= 1; i--) {
        list = mita_cons(mita_string(mita_argv[i], (int64_t)strlen(mita_argv[i])), list);
    }
    return list;
}

static const struct mita_string *text_value(mita_value value, const char *what);

mita_value mita_null(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_NIL);
}

mita_value mita_consp(mita_value value) {
    return mita_bool(value.tag == MITA_TAG_CONS);
}

mita_value mita_atom(mita_value value) {
    return mita_bool(value.tag != MITA_TAG_CONS);
}

mita_value mita_sys_string_concat(mita_value *args, int64_t argc) {
    int64_t total = 0;
    for (int64_t i = 0; i < argc; i++) {
        total += text_value(args[i], "sys_string_concat")->len;
    }
    char *buffer = (char *)xmalloc((size_t)total + 1);
    int64_t offset = 0;
    for (int64_t i = 0; i < argc; i++) {
        const struct mita_string *text = text_value(args[i], "sys_string_concat");
        memcpy(buffer + offset, text->data, (size_t)text->len);
        offset += text->len;
    }
    buffer[offset] = '\0';
    mita_value result = mita_string(buffer, total);
    free(buffer);
    return result;
}

mita_value mita_sys_string_ends_with(mita_value text, mita_value suffix) {
    const struct mita_string *haystack = text_value(text, "sys_string_ends_with");
    const struct mita_string *needle = text_value(suffix, "sys_string_ends_with");
    if (needle->len > haystack->len) {
        return mita_bool(0);
    }
    return mita_bool(memcmp(haystack->data + haystack->len - needle->len,
                            needle->data, (size_t)needle->len) == 0);
}

mita_value mita_sys_log(mita_value text) {
    const struct mita_string *value = text_value(text, "sys_log");
    fwrite(value->data, 1, (size_t)value->len, stdout);
    putchar('\n');
    fflush(stdout);
    return mita_nil();
}

mita_value mita_sys_url_decode(mita_value text) {
    const struct mita_string *input = text_value(text, "sys_url_decode");
    char *output = (char *)xmalloc((size_t)input->len + 1);
    size_t written = 0;
    for (int64_t i = 0; i < input->len; i++) {
        char ch = input->data[i];
        if (ch == '%' && i + 2 < input->len) {
            int high = input->data[i + 1];
            int low = input->data[i + 2];
            int value = -1;
            if (high >= '0' && high <= '9') value = (high - '0') * 16;
            else if (high >= 'a' && high <= 'f') value = (high - 'a' + 10) * 16;
            else if (high >= 'A' && high <= 'F') value = (high - 'A' + 10) * 16;
            if (value >= 0) {
                if (low >= '0' && low <= '9') value += low - '0';
                else if (low >= 'a' && low <= 'f') value += low - 'a' + 10;
                else if (low >= 'A' && low <= 'F') value += low - 'A' + 10;
                else value = -1;
            }
            if (value >= 0) {
                output[written++] = (char)value;
                i += 2;
                continue;
            }
            output[written++] = ch;
        } else if (ch == '+') {
            output[written++] = ' ';
        } else {
            output[written++] = ch;
        }
    }
    mita_value result = mita_string(output, (int64_t)written);
    free(output);
    return result;
}

static size_t http_body_start(const struct mita_string *response) {
    for (int64_t i = 0; i + 3 < response->len; i++) {
        if (memcmp(response->data + i, "\r\n\r\n", 4) == 0) {
            return (size_t)i + 4;
        }
    }
    for (int64_t i = 0; i + 1 < response->len; i++) {
        if (memcmp(response->data + i, "\n\n", 2) == 0) {
            return (size_t)i + 2;
        }
    }
    return (size_t)response->len;
}

mita_value mita_sys_http_body_length(mita_value response) {
    const struct mita_string *text = text_value(response, "sys_http_body_length");
    return mita_int((int64_t)((size_t)text->len - http_body_start(text)));
}

mita_value mita_sys_time_clf(void) {
    time_t now = time(0);
    struct tm tm;
    char buffer[64];
    if (!gmtime_r(&now, &tm) ||
        strftime(buffer, sizeof(buffer), "%d/%b/%Y:%H:%M:%S +0000", &tm) == 0) {
        return mita_string("01/Jan/1970:00:00:00 +0000", 26);
    }
    return mita_string(buffer, (int64_t)strlen(buffer));
}

static const char *status_text(int64_t code) {
    switch (code) {
    case 200: return "OK";
    case 201: return "Created";
    case 204: return "No Content";
    case 301: return "Moved Permanently";
    case 302: return "Found";
    case 400: return "Bad Request";
    case 401: return "Unauthorized";
    case 403: return "Forbidden";
    case 404: return "Not Found";
    case 405: return "Method Not Allowed";
    case 500: return "Internal Server Error";
    case 502: return "Bad Gateway";
    case 503: return "Service Unavailable";
    default: return "Unknown";
    }
}

mita_value mita_sys_http_response(mita_value code, mita_value body,
                                  mita_value content_type) {
    int64_t status = code.tag == MITA_TAG_INT ? code.payload : 200;
    const struct mita_string *body_text = text_value(body, "sys_http_response");
    const struct mita_string *type_text = text_value(content_type, "sys_http_response");
    char date[64];
    time_t now = time(0);
    struct tm tm;
    if (!gmtime_r(&now, &tm) ||
        strftime(date, sizeof(date), "%a, %d %b %Y %H:%M:%S GMT", &tm) == 0) {
        snprintf(date, sizeof(date), "Thu, 01 Jan 1970 00:00:00 GMT");
    }
    size_t total = (size_t)body_text->len + (size_t)type_text->len + 256;
    char *buffer = (char *)xmalloc(total);
    int head = snprintf(
        buffer, total,
        "HTTP/1.1 %lld %s\r\nDate: %s\r\nContent-Type: %.*s\r\n"
        "Content-Length: %lld\r\nConnection: close\r\n\r\n",
        (long long)status, status_text(status), date, (int)type_text->len,
        type_text->data, (long long)body_text->len);
    memcpy(buffer + head, body_text->data, (size_t)body_text->len);
    mita_value result = mita_string(buffer, head + body_text->len);
    free(buffer);
    return result;
}

static int64_t as_fd(mita_value value, const char *what);


/* ===== optional OpenSSL TLS support (loaded dynamically) ===== */

struct tls_api {
    int loaded;
    int available;
    void *ssl_lib;
    void *crypto_lib;
    void *(*server_method)(void);
    void *(*ctx_new)(const void *);
    void (*ctx_free)(void *);
    int (*use_certificate_file)(void *, const char *, int);
    int (*use_private_key_file)(void *, const char *, int);
    int (*check_private_key)(const void *);
    void *(*ssl_new)(void *);
    void (*ssl_free)(void *);
    int (*set_fd)(void *, int);
    int (*accept)(void *);
    int (*read)(void *, void *, int);
    int (*write)(void *, const void *, int);
    int (*shutdown)(void *);
    unsigned long (*err_get_error)(void);
};

#ifndef MITA_ESP_IDF
static struct tls_api mita_tls;
static struct { int fd; void *ctx; } tls_listeners[256];
static int tls_listener_count = 0;
static struct { int fd; void *ssl; } tls_streams[256];
static int tls_stream_count = 0;

static void *tls_sym(void *lib, const char *name) {
    void *symbol = dlsym(lib, name);
    if (!symbol) {
        mita_panic("TLS: OpenSSL symbol not found");
    }
    return symbol;
}

static void tls_init(void) {
    if (mita_tls.loaded) {
        return;
    }
    mita_tls.loaded = 1;
    mita_tls.ssl_lib = dlopen("libssl.so.3", RTLD_LAZY);
    if (!mita_tls.ssl_lib) {
        mita_tls.ssl_lib = dlopen("libssl.so", RTLD_LAZY);
    }
    mita_tls.crypto_lib = dlopen("libcrypto.so.3", RTLD_LAZY);
    if (!mita_tls.crypto_lib) {
        mita_tls.crypto_lib = dlopen("libcrypto.so", RTLD_LAZY);
    }
    if (!mita_tls.ssl_lib || !mita_tls.crypto_lib) {
        mita_tls.available = 0;
        return;
    }
    mita_tls.available = 1;
#define TLS_SYM(field, name) *(void **)(&mita_tls.field) = tls_sym(mita_tls.ssl_lib, name)
    TLS_SYM(server_method, "TLS_server_method");
    TLS_SYM(ctx_new, "SSL_CTX_new");
    TLS_SYM(ctx_free, "SSL_CTX_free");
    TLS_SYM(use_certificate_file, "SSL_CTX_use_certificate_file");
    TLS_SYM(use_private_key_file, "SSL_CTX_use_PrivateKey_file");
    TLS_SYM(check_private_key, "SSL_CTX_check_private_key");
    TLS_SYM(ssl_new, "SSL_new");
    TLS_SYM(ssl_free, "SSL_free");
    TLS_SYM(set_fd, "SSL_set_fd");
    TLS_SYM(accept, "SSL_accept");
    TLS_SYM(read, "SSL_read");
    TLS_SYM(write, "SSL_write");
    TLS_SYM(shutdown, "SSL_shutdown");
    *(void **)(&mita_tls.err_get_error) = tls_sym(mita_tls.crypto_lib, "ERR_get_error");
#undef TLS_SYM
}

static void *tls_ctx_for_fd(int fd) {
    for (int i = 0; i < tls_listener_count; i++) {
        if (tls_listeners[i].fd == fd) {
            return tls_listeners[i].ctx;
        }
    }
    return 0;
}

static void *tls_ssl_for_fd(int fd) {
    for (int i = 0; i < tls_stream_count; i++) {
        if (tls_streams[i].fd == fd) {
            return tls_streams[i].ssl;
        }
    }
    return 0;
}

static void tls_forget_fd(int fd) {
    for (int i = 0; i < tls_stream_count; i++) {
        if (tls_streams[i].fd == fd) {
            tls_streams[i] = tls_streams[--tls_stream_count];
            return;
        }
    }
}

static void tls_forget_listener(int fd) {
    for (int i = 0; i < tls_listener_count; i++) {
        if (tls_listeners[i].fd == fd) {
            tls_listeners[i] = tls_listeners[--tls_listener_count];
            return;
        }
    }
}

mita_value mita_sys_read_http(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_read_http");
    void *ssl = tls_ssl_for_fd((int)raw);
    size_t capacity = 8192;
    size_t length = 0;
    char *buffer = (char *)xmalloc(capacity);
    size_t header_end = 0;
    int64_t content_length = -1;
    while (1) {
        if (length + 4096 + 1 > capacity) {
            capacity *= 2;
            buffer = (char *)realloc(buffer, capacity);
        }
        ssize_t n = ssl ? mita_tls.read(ssl, buffer + length, 4096)
                        : read((int)raw, buffer + length, 4096);
        if (n <= 0) {
            break;
        }
        length += (size_t)n;
        buffer[length] = '\0';
        if (header_end == 0) {
            for (size_t i = 0; i + 3 < length; i++) {
                if (memcmp(buffer + i, "\r\n\r\n", 4) == 0) {
                    header_end = i + 4;
                    break;
                }
            }
            if (header_end > 0) {
                for (size_t i = 0; i + 15 < header_end; i++) {
                    if (strncasecmp(buffer + i, "content-length:", 15) == 0) {
                        content_length = strtoll(buffer + i + 15, 0, 10);
                        break;
                    }
                }
            }
        }
        if (header_end > 0 &&
            (content_length < 0 ||
             length >= header_end + (size_t)content_length)) {
            break;
        }
    }
    if (length == 0) {
        free(buffer);
        return mita_nil();
    }
    mita_value result = mita_string(buffer, (int64_t)length);
    free(buffer);
    return result;
}

#endif
static char *trim(char *text) {
    while (*text == ' ' || *text == '\t' || *text == '\r') text++;
    char *end = text + strlen(text);
    while (end > text && (end[-1] == ' ' || end[-1] == '\t' || end[-1] == '\r')) {
        end--;
    }
    *end = '\0';
    return text;
}

mita_value mita_sys_http_parse_request(mita_value raw) {
    if (raw.tag != MITA_TAG_STRING && raw.tag != MITA_TAG_SYMBOL) {
        return mita_nil();
    }
    const struct mita_string *text = text_value(raw, "sys_http_parse_request");
    char *copy = (char *)xmalloc((size_t)text->len + 1);
    memcpy(copy, text->data, (size_t)text->len);
    copy[text->len] = '\0';
    char *head = copy;
    char *body = strstr(copy, "\r\n\r\n");
    if (body) {
        *body = '\0';
        body += 4;
    } else {
        body = strstr(copy, "\n\n");
        if (body) {
            *body = '\0';
            body += 2;
        } else {
            body = copy + strlen(copy);
        }
    }
    char *line = head;
    char *next = strstr(line, "\r\n");
    if (!next) next = strchr(line, '\n');
    if (next) {
        *next = '\0';
        next += (next[1] == '\n') ? 2 : 1;
    }
    char *method = "GET";
    char *path = "/";
    char *query = "";
    char *version = "HTTP/1.1";
    {
        char *save = 0;
        char *token = strtok_r(line, " \t", &save);
        if (token) method = token;
        token = strtok_r(0, " \t", &save);
        if (token) path = token;
        token = strtok_r(0, " \t", &save);
        if (token) version = token;
    }
    char *question = strchr(path, '?');
    if (question) {
        *question = '\0';
        query = question + 1;
    }
    char *header_lines[128];
    int header_count = 0;
    while (next && *next && header_count < 128) {
        char *header = next;
        next = strstr(header, "\r\n");
        if (!next) next = strchr(header, '\n');
        if (next) {
            *next = '\0';
            next += (next[1] == '\n') ? 2 : 1;
        }
        header_lines[header_count++] = header;
    }
    mita_value headers = mita_nil();
    for (int i = header_count - 1; i >= 0; i--) {
        char *header = header_lines[i];
        char *colon = strchr(header, ':');
        if (!colon) {
            continue;
        }
        *colon = '\0';
        char *key = trim(header);
        char *value = trim(colon + 1);
        mita_value pair = mita_cons(mita_string(key, (int64_t)strlen(key)),
                                    mita_string(value, (int64_t)strlen(value)));
        headers = mita_cons(pair, headers);
    }
    mita_value result = mita_nil();
    result = mita_cons(mita_string(body, (int64_t)strlen(body)), result);
    result = mita_cons(headers, result);
    result = mita_cons(mita_string(version, (int64_t)strlen(version)), result);
    result = mita_cons(mita_string(query, (int64_t)strlen(query)), result);
    result = mita_cons(mita_string(path, (int64_t)strlen(path)), result);
    result = mita_cons(mita_string(method, (int64_t)strlen(method)), result);
    free(copy);
    return result;
}

static const char *log_text(mita_value value) {
    if (value.tag == MITA_TAG_STRING || value.tag == MITA_TAG_SYMBOL) {
        return text_value(value, "sys_access_log")->data;
    }
    return "-";
}

mita_value mita_sys_access_log(mita_value peer, mita_value method,
                               mita_value path, mita_value query,
                               mita_value version, mita_value response) {
    const char *peer_text = log_text(peer);
    const char *method_text = log_text(method);
    const char *path_text = log_text(path);
    const char *query_text = log_text(query);
    const char *version_text = log_text(version);
    const char *response_text = log_text(response);
    const char *status = "-";
    const char *space = strchr(response_text, ' ');
    if (space) {
        status = space + 1;
        char *end = (char *)strchr(status, ' ');
        if (end) {
            static char status_buffer[16];
            size_t len = (size_t)(end - status);
            if (len >= sizeof(status_buffer)) len = sizeof(status_buffer) - 1;
            memcpy(status_buffer, status, len);
            status_buffer[len] = '\0';
            status = status_buffer;
        }
    }
    int64_t bytes = 0;
    const struct mita_string *response_value =
        (const struct mita_string *)(intptr_t)response.payload;
    if (response.tag == MITA_TAG_STRING || response.tag == MITA_TAG_SYMBOL) {
        bytes = response_value->len - (int64_t)http_body_start(response_value);
    }
    char timestamp[64];
    time_t now = time(0);
    struct tm tm;
    if (!gmtime_r(&now, &tm) ||
        strftime(timestamp, sizeof(timestamp), "%d/%b/%Y:%H:%M:%S +0000", &tm) == 0) {
        snprintf(timestamp, sizeof(timestamp), "01/Jan/1970:00:00:00 +0000");
    }
    printf("%s - - [%s] \"%s %s%s%s %s\" %s %lld\n", peer_text, timestamp,
           method_text, path_text, query_text[0] ? "?" : "", query_text,
           version_text, status, (long long)bytes);
    fflush(stdout);
    return mita_nil();
}

#ifndef MITA_ESP_IDF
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

mita_value mita_sys_tls_listen(mita_value port, mita_value host,
                               mita_value cert, mita_value key) {
    tls_init();
    if (!mita_tls.available) {
        mita_panic("sys_tls_listen: OpenSSL is not available");
    }
    mita_value fd_value = mita_sys_listen(port, host);
    int fd = (int)fd_value.payload;
    if (fd < 0) {
        return fd_value;
    }
    void *ctx = mita_tls.ctx_new(mita_tls.server_method());
    if (!ctx) {
        close(fd);
        mita_panic("sys_tls_listen: SSL_CTX_new failed");
    }
    const struct mita_string *cert_text = text_value(cert, "sys_tls_listen");
    const struct mita_string *key_text = text_value(key, "sys_tls_listen");
    if (mita_tls.use_certificate_file(ctx, cert_text->data, 1) != 1 ||
        mita_tls.use_private_key_file(ctx, key_text->data, 1) != 1 ||
        mita_tls.check_private_key(ctx) != 1) {
        mita_tls.ctx_free(ctx);
        close(fd);
        mita_panic("sys_tls_listen: cannot load certificate/private key");
    }
    if (tls_listener_count < 256) {
        tls_listeners[tls_listener_count].fd = fd;
        tls_listeners[tls_listener_count].ctx = ctx;
        tls_listener_count++;
    }
    return fd_value;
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
    if (client < 0) {
        return mita_int(client);
    }
    void *ctx = tls_ctx_for_fd((int)raw);
    if (ctx) {
        tls_init();
        void *ssl = mita_tls.ssl_new(ctx);
        if (!ssl || mita_tls.set_fd(ssl, client) != 1 ||
            mita_tls.accept(ssl) != 1) {
            if (ssl) {
                mita_tls.ssl_free(ssl);
            }
            close(client);
            return mita_int(-1);
        }
        if (tls_stream_count < 256) {
            tls_streams[tls_stream_count].fd = client;
            tls_streams[tls_stream_count].ssl = ssl;
            tls_stream_count++;
        }
    }
    return mita_int(client);
}

mita_value mita_sys_read(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_read");
    char buffer[65536];
    void *ssl = tls_ssl_for_fd((int)raw);
    ssize_t n = ssl ? mita_tls.read(ssl, buffer, sizeof(buffer))
                    : read((int)raw, buffer, sizeof(buffer));
    if (n <= 0) {
        return mita_nil();
    }
    return mita_string(buffer, (int64_t)n);
}

mita_value mita_sys_write(mita_value fd, mita_value data) {
    int64_t raw = as_fd(fd, "sys_write");
    const struct mita_string *text = text_value(data, "sys_write");
    void *ssl = tls_ssl_for_fd((int)raw);
    size_t sent = 0;
    while (sent < (size_t)text->len) {
        ssize_t n = ssl ? mita_tls.write(ssl, text->data + sent, (int)(text->len - sent))
                        : write((int)raw, text->data + sent, (size_t)text->len - sent);
        if (n <= 0) {
            return mita_int(-1);
        }
        sent += (size_t)n;
    }
    return mita_int((int64_t)sent);
}

mita_value mita_sys_close(mita_value fd) {
    int64_t raw = as_fd(fd, "sys_close");
    void *ssl = tls_ssl_for_fd((int)raw);
    if (ssl) {
        mita_tls.shutdown(ssl);
        mita_tls.ssl_free(ssl);
        tls_forget_fd((int)raw);
    }
    void *ctx = tls_ctx_for_fd((int)raw);
    if (ctx) {
        mita_tls.ctx_free(ctx);
        tls_forget_listener((int)raw);
    }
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

#endif
struct ffi_handle {
    char *path;
    void *handle;
};

#ifndef MITA_ESP_IDF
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

#endif
static void print_string(const struct mita_string *s) {
    fwrite(s->data, 1, (size_t)s->len, mita_print_stream);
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
    char buffer[64];
    int len;
    if (value.tag == MITA_TAG_INT) {
        len = snprintf(buffer, sizeof(buffer), "%lld", (long long)value.payload);
    } else if (value.tag == MITA_TAG_FLOAT) {
        double number;
        memcpy(&number, &value.payload, sizeof(number));
        len = snprintf(buffer, sizeof(buffer), "%.17g", number);
        if (len > 0 && !strchr(buffer, '.') && !strchr(buffer, 'e') && !strchr(buffer, 'E')) {
            len += snprintf(buffer + len, sizeof(buffer) - (size_t)len, ".0");
        }
    } else {
        mita_panic("number->string: expected number");
    }
    return mita_string(buffer, len);
}

static void print_value(mita_value v, int display);
static void print_cons_body(const struct mita_cons *c, int display);

static void print_char_raw(uint32_t cp) {
    if (cp < 0x80) {
        fputc((int)cp, mita_print_stream);
    } else if (cp < 0x800) {
        fputc(0xC0 | (int)(cp >> 6), mita_print_stream);
        fputc(0x80 | (int)(cp & 0x3F), mita_print_stream);
    } else if (cp < 0x10000) {
        fputc(0xE0 | (int)(cp >> 12), mita_print_stream);
        fputc(0x80 | (int)((cp >> 6) & 0x3F), mita_print_stream);
        fputc(0x80 | (int)(cp & 0x3F), mita_print_stream);
    } else {
        fputc(0xF0 | (int)(cp >> 18), mita_print_stream);
        fputc(0x80 | (int)((cp >> 12) & 0x3F), mita_print_stream);
        fputc(0x80 | (int)((cp >> 6) & 0x3F), mita_print_stream);
        fputc(0x80 | (int)(cp & 0x3F), mita_print_stream);
    }
}

static void print_char_literal(uint32_t cp) {
    fputs("#\\", mita_print_stream);
    switch (cp) {
    case ' ': fputs("space", mita_print_stream); break;
    case '\n': fputs("newline", mita_print_stream); break;
    case '\t': fputs("tab", mita_print_stream); break;
    case '\r': fputs("return", mita_print_stream); break;
    case 0: fputs("nul", mita_print_stream); break;
    case '\\': fputs("backslash", mita_print_stream); break;
    default:
        if (cp >= 0x20 && cp < 0x7F) {
            fputc((int)cp, mita_print_stream);
        } else {
            fprintf(mita_print_stream, "x%X", cp);
        }
    }
}

/* Matches Value's Display in src/vm/value.rs. `display` leaves strings
 * unquoted; write/print mode quotes them. */
static void print_value(mita_value v, int display) {
    switch (v.tag) {
    case MITA_TAG_NIL:
        fputs("nil", mita_print_stream);
        break;
    case MITA_TAG_BOOL:
        fputs(v.payload ? "da" : "nye", mita_print_stream);
        break;
    case MITA_TAG_INT:
        fprintf(mita_print_stream, "%lld", (long long)v.payload);
        break;
    case MITA_TAG_FLOAT: {
        double number;
        memcpy(&number, &v.payload, sizeof(number));
        fprintf(mita_print_stream, "%.17g", number);
        break;
    }
    case MITA_TAG_CHAR:
        if (display) {
            print_char_raw((uint32_t)v.payload);
        } else {
            print_char_literal((uint32_t)v.payload);
        }
        break;
    case MITA_TAG_STRING:
        if (!display) {
            fputc('"', mita_print_stream);
        }
        print_string((const struct mita_string *)(intptr_t)v.payload);
        if (!display) {
            fputc('"', mita_print_stream);
        }
        break;
    case MITA_TAG_SYMBOL:
        print_string((const struct mita_string *)(intptr_t)v.payload);
        break;
    case MITA_TAG_CONS: {
        const struct mita_cons *c = (const struct mita_cons *)(intptr_t)v.payload;
        fputc('(', mita_print_stream);
        print_cons_body(c, display);
        fputc(')', mita_print_stream);
        break;
    }
    case MITA_TAG_HASH:
        fprintf(mita_print_stream, "#<mitotiga %lld>", (long long)((struct mita_hash *)(intptr_t)v.payload)->len);
        break;
    case MITA_TAG_STRUCT: {
        struct mita_struct *record = (struct mita_struct *)(intptr_t)v.payload;
        fputs("#<", mita_print_stream);
        print_value(record->name, 1);
        for (int64_t i = 0; i < record->len; i++) {
            fputc(' ', mita_print_stream);
            print_value(record->fields[i], display);
        }
        fputc('>', mita_print_stream);
        break;
    }
    case MITA_TAG_BYTES: {
        struct mita_bytes *bytes = (struct mita_bytes *)(intptr_t)v.payload;
        fputs("#u8(", mita_print_stream);
        for (int64_t i = 0; i < bytes->len; i++) {
            if (i > 0) {
                fputc(' ', mita_print_stream);
            }
            fprintf(mita_print_stream, "%u", (unsigned)bytes->data[i]);
        }
        fputc(')', mita_print_stream);
        break;
    }
    case MITA_TAG_VECTOR: {
        struct mita_vector *vector = (struct mita_vector *)(intptr_t)v.payload;
        fputs("#(", mita_print_stream);
        for (int64_t i = 0; i < vector->len; i++) {
            if (i > 0) {
                fputc(' ', mita_print_stream);
            }
            print_value(vector->items[i], display);
        }
        fputc(')', mita_print_stream);
        break;
    }
    case MITA_TAG_CLOSURE:
        fputs("<closure>", mita_print_stream);
        break;
    default:
        fputs("<unknown>", mita_print_stream);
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
        fputc(' ', mita_print_stream);
        print_cons_body((const struct mita_cons *)(intptr_t)cdr.payload, display);
    } else {
        fputs(" . ", mita_print_stream);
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

#ifndef MITA_ESP_IDF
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
#endif
