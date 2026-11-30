#ifndef MITA_RUNTIME_H
#define MITA_RUNTIME_H

#include <stdint.h>

/*
 * Native runtime for the MITA MLIR backend.
 *
 * Every MITA value is a (tag, payload) pair. The MLIR backend lowers every
 * value to `!llvm.struct<(i64, i64)>`, so this struct must stay exactly two
 * int64_t fields (16 bytes, natural alignment) with no padding surprises on
 * x86-64 / aarch64 / riscv64.
 */

/* Tag values carried in mita_value.tag. */
#define MITA_TAG_NIL 0
#define MITA_TAG_BOOL 1
#define MITA_TAG_INT 2
#define MITA_TAG_STRING 3
#define MITA_TAG_SYMBOL 4
#define MITA_TAG_CONS 5
#define MITA_TAG_CLOSURE 6
#define MITA_TAG_FLOAT 7
#define MITA_TAG_CHAR 8
#define MITA_TAG_VECTOR 9
#define MITA_TAG_BYTES 10
#define MITA_TAG_HASH 11
#define MITA_TAG_STRUCT 12
#define MITA_TAG_PORT 13

typedef struct {
    int64_t tag;
    int64_t payload;
} mita_value;

/* A compiled MITA function: (env, args, argc) -> result. */
typedef mita_value (*mita_fn)(void *env, mita_value *args, int64_t argc);

/* Cons cell: payload points at one of these. */
struct mita_cons {
    mita_value car;
    mita_value cdr;
};

/* String / symbol backing store: payload points at one of these. */
struct mita_string {
    int64_t len;
    char data[];
};

/* Mutable cell used for captured variables. */
struct mita_cell {
    mita_value value;
};

/* Closure: payload points at one of these. */
struct mita_closure {
    mita_fn fn;
    int64_t arity;
    int64_t variadic;
    void *env;
    int64_t env_len;
};

/* Constructors. */
mita_value mita_nil(void);
mita_value mita_bool(int64_t v);
mita_value mita_int(int64_t v);
mita_value mita_float(double v);
mita_value mita_char(int64_t codepoint);
mita_value mita_string(const char *data, int64_t len);
mita_value mita_symbol(const char *data, int64_t len);
mita_value mita_cons(mita_value car, mita_value cdr);

/* Vectors. */
mita_value mita_vector(mita_value *items, int64_t len);
mita_value mita_make_vector(mita_value len, mita_value fill);
mita_value mita_vector_p(mita_value value);
mita_value mita_vector_length(mita_value value);
mita_value mita_vector_ref(mita_value value, mita_value index);
mita_value mita_vector_set(mita_value value, mita_value index, mita_value item);
mita_value mita_vector_to_list(mita_value value);
mita_value mita_list_to_vector(mita_value value);

/* Bytevectors. */
mita_value mita_bytes(mita_value *items, int64_t len);
mita_value mita_make_bytes(mita_value len, mita_value fill);
mita_value mita_bytes_p(mita_value value);
mita_value mita_bytes_length(mita_value value);
mita_value mita_bytes_ref(mita_value value, mita_value index);
mita_value mita_bytes_set(mita_value value, mita_value index, mita_value byte);
mita_value mita_bytes_to_list(mita_value value);
mita_value mita_list_to_bytes(mita_value value);

/* Hash tables. */
mita_value mita_make_hash_table(void);
mita_value mita_hash_p(mita_value value);
mita_value mita_hash_set(mita_value table, mita_value key, mita_value value);
mita_value mita_hash_ref(mita_value table, mita_value key);
mita_value mita_hash_ref_default(mita_value table, mita_value key, mita_value fallback);
mita_value mita_hash_has_key(mita_value table, mita_value key);
mita_value mita_hash_delete(mita_value table, mita_value key);
mita_value mita_hash_count(mita_value table);
mita_value mita_hash_keys(mita_value table);
mita_value mita_hash_values(mita_value table);

/* Structs. */
mita_value mita_make_struct(mita_value *args, int64_t argc);
mita_value mita_struct_p(mita_value value);
mita_value mita_struct_name(mita_value value);
mita_value mita_struct_length(mita_value value);
mita_value mita_struct_ref(mita_value value, mita_value index);
mita_value mita_struct_set(mita_value value, mita_value index, mita_value item);

/* Ports. */
mita_value mita_open_output_string(void);
mita_value mita_open_input_string(mita_value text);
mita_value mita_open_input_file(mita_value path);
mita_value mita_open_output_file(mita_value path);
mita_value mita_port_p(mita_value value);
mita_value mita_write_to(mita_value *args, int64_t argc);
mita_value mita_display_to(mita_value *args, int64_t argc);
mita_value mita_write_string(mita_value port, mita_value text);
mita_value mita_get_output_string(mita_value port);
mita_value mita_read_line(mita_value port);
mita_value mita_read_char(mita_value port);
mita_value mita_close_port(mita_value port);

/* Build a list from args[start..argc]. */
mita_value mita_rest_list(mita_value *args, int64_t start, int64_t argc);

/* Accessors. lawa/kucha on non-cons return nil. */
mita_value mita_car(mita_value v);
mita_value mita_cdr(mita_value v);

/* Arithmetic: numbers only; type errors and division by zero abort. */
mita_value mita_add(mita_value a, mita_value b);
mita_value mita_sub(mita_value a, mita_value b);
mita_value mita_mul(mita_value a, mita_value b);
mita_value mita_div(mita_value a, mita_value b);

/* eq/ne are structural (strings/symbols by content); lt/gt/le/ge numeric. */
mita_value mita_eq(mita_value a, mita_value b);
mita_value mita_ne(mita_value a, mita_value b);
mita_value mita_lt(mita_value a, mita_value b);
mita_value mita_gt(mita_value a, mita_value b);
mita_value mita_le(mita_value a, mita_value b);
mita_value mita_ge(mita_value a, mita_value b);

/* Only bool true (tag=1, payload=1) is truthy. */
int64_t mita_truthy(mita_value v);

/* Cells for captured variables. */
int64_t mita_cell_new(mita_value value);
mita_value mita_cell_get(int64_t cell);
mita_value mita_cell_set(int64_t cell, mita_value value);

/* Closures and calls. */
mita_value mita_make_closure(void *fn, int64_t arity, int64_t variadic);
mita_value mita_make_closure_env(void *fn, int64_t arity, int64_t variadic,
                                 void *env, int64_t env_len);
void *mita_env_alloc(int64_t len);
void *mita_env_set(void *env, int64_t index, int64_t cell);
int64_t mita_env_cell(void *env, int64_t index);
mita_value mita_call(mita_value fn, mita_value *args, int64_t argc);

/* Printing. mita_print emits args space-separated + newline; mita_print_value
 * emits one value + newline. Both return nil. */
mita_value mita_print(mita_value *args, int64_t argc);
mita_value mita_print_value(mita_value v);

/* String helpers (Unicode scalar indices, matching the VM subset). */
mita_value mita_string_length_chars(mita_value value);
mita_value mita_substring2(mita_value value, mita_value start);
mita_value mita_substring3(mita_value value, mita_value start, mita_value end);
mita_value mita_string_eq(mita_value *args, int64_t argc);
mita_value mita_string_to_symbol(mita_value value);
mita_value mita_symbol_to_string(mita_value value);
mita_value mita_number_to_string(mita_value value);
mita_value mita_display(mita_value *args, int64_t argc);
mita_value mita_write(mita_value *args, int64_t argc);

/* Explicit conservative mark-sweep collection for heap values. */
mita_value mita_gc_collect(void);
mita_value mita_gc_count(void);

/* Conditions. */
mita_value mita_guard(mita_value handler, mita_value body);
mita_value mita_unwind_protect(mita_value body, mita_value cleanup);
mita_value mita_throw(mita_value value);

/* Predicates. */
mita_value mita_null(mita_value value);
mita_value mita_consp(mita_value value);
mita_value mita_atom(mita_value value);

/* String and HTTP helpers. */
mita_value mita_sys_string_concat(mita_value *args, int64_t argc);
mita_value mita_sys_string_ends_with(mita_value text, mita_value suffix);
mita_value mita_sys_log(mita_value text);
mita_value mita_sys_url_decode(mita_value text);
mita_value mita_sys_http_body_length(mita_value response);
mita_value mita_sys_time_clf(void);
mita_value mita_sys_http_response(mita_value code, mita_value body,
                                  mita_value content_type);
mita_value mita_sys_read_http(mita_value fd);
mita_value mita_sys_http_parse_request(mita_value raw);
mita_value mita_sys_access_log(mita_value peer, mita_value method,
                               mita_value path, mita_value query,
                               mita_value version, mita_value response);

/* TCP sockets (file descriptors are plain integers). */
mita_value mita_sys_listen(mita_value port, mita_value host);
mita_value mita_sys_accept(mita_value fd);
mita_value mita_sys_connect(mita_value host, mita_value port);
mita_value mita_sys_read(mita_value fd);
mita_value mita_sys_write(mita_value fd, mita_value data);
mita_value mita_sys_close(mita_value fd);
mita_value mita_sys_peer_addr(mita_value fd);

/* Files and string search. */
mita_value mita_read_file(mita_value path);
mita_value mita_file_exists(mita_value path);
mita_value mita_string_find(mita_value text, mita_value needle);

/* Process arguments. */
void mita_set_args(int argc, char **argv);
mita_value mita_sys_args(void);

/* FFI: call a C function from a shared library with 0-2 int/string args.
 * The int variant returns a number; the str variant wraps a char* result. */
mita_value mita_ffi_int(mita_value lib, mita_value name, mita_value *args,
                        int64_t argc);
mita_value mita_ffi_str(mita_value lib, mita_value name, mita_value *args,
                        int64_t argc);

/* Fatal runtime error: print message to stderr and abort. */
_Noreturn void mita_panic(const char *msg);

/* Syscall/process primitives. */
mita_value mita_syscall(mita_value nr, mita_value a1, mita_value a2,
                        mita_value a3, mita_value a4, mita_value a5,
                        mita_value a6);
mita_value mita_getpid(void);
mita_value mita_getppid(void);
mita_value mita_getuid(void);
mita_value mita_geteuid(void);
mita_value mita_getgid(void);
mita_value mita_getegid(void);
mita_value mita_kill(mita_value pid, mita_value sig);
mita_value mita_raise(mita_value sig);
mita_value mita_sys_exit(mita_value code);
mita_value mita_sigaction(mita_value sig, mita_value handler, mita_value flags);

#endif /* MITA_RUNTIME_H */
