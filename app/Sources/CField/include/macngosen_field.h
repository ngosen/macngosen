// The C interface of crates/macngosen-field. Keep in step with src/ffi.rs.
#ifndef MACNGOSEN_FIELD_H
#define MACNGOSEN_FIELD_H

#include <stddef.h>
#include <stdint.h>

#define MNF_ABI_VERSION 1
#define MNF_PASS 0
#define MNF_REPLACE 1
#define MNF_ERROR (-1)
#define MNF_KEY_CHAR 0
#define MNF_KEY_ENTER 1
// UTF-16 units to read before the caret.
#define MNF_READ_UTF16 128

typedef struct MnfField MnfField;

// Answers: 0 no, 1 yes, anything else unknown.
typedef struct {
    uint8_t secure_input;
    uint8_t password;
    uint8_t document_access;
    uint8_t has_selection;
    uint64_t caret;
    uint64_t selection_len;
    const uint16_t *before;
    size_t before_len;
    // 0: cannot be read. 1: nothing after the caret. 2: `after` holds it.
    uint8_t after_state;
    uint32_t after;
} MnfReading;

typedef struct {
    size_t delete_utf16;
    uint16_t *insert;
    size_t insert_len;
    size_t read_back_utf16;
    uint8_t pass_key;
} MnfEdit;

uint32_t mnf_abi_version(void);
MnfField *mnf_new(void);
void mnf_free(MnfField *field);
void mnf_activated(MnfField *field);
void mnf_moved(MnfField *field);
void mnf_password_seen(MnfField *field);
// The row of the decision table that refused the last key, 0 for none.
uint32_t mnf_refusal(const MnfField *field);
int32_t mnf_key(MnfField *field, uint8_t key_kind, uint32_t key, const MnfReading *reading, MnfEdit *out);
void mnf_edit_free(uint16_t *insert, size_t len);
int32_t mnf_written(MnfField *field, const uint16_t *read_back, size_t len, uint8_t has_caret, uint64_t caret);

#endif
