#include <stdio.h>
#include <stdlib.h>
#include <assert.h>
#include <string.h>

#include <secp256k1.h>
#include <secp256k1_ecdh.h>

void print_hex(unsigned char* bin, size_t len) {
    for (size_t i = 0; i < len; i++) {
        printf("%02x", bin[i]);
    }
    printf("\n");
}

int hex_to_bin(const char* hex, unsigned char* bin, size_t bin_len) {
    size_t hex_len = strlen(hex);
    if (hex_len != bin_len * 2) return 0;
    for (size_t i = 0; i < bin_len; i++) {
        unsigned int byte;
        if (sscanf(hex + 2*i, "%02x", &byte) != 1) return 0;
        bin[i] = (unsigned char)byte;
    }
    return 1;
}

int main(int argc, char** argv) {
    unsigned char seckey[32];
    unsigned char pubkey[33];
    unsigned char shared_secret[32];
    secp256k1_pubkey pk;
    int return_val;
    secp256k1_context* ctx = secp256k1_context_create(SECP256K1_CONTEXT_SIGN);

    if (argc != 3) {
        fprintf(stderr, "Usage: %s <my_private_key_hex> <their_pubkey_hex>\n", argv[0]);
        fprintf(stderr, "  <my_private_key_hex>: 64 hex chars (32 bytes) - your private key\n");
        fprintf(stderr, "  <their_pubkey_hex>: 66 hex chars (33 bytes compressed) - their public key\n");
        fprintf(stderr, "Example: %s 0000000000000000000000000000000000000000000000000000000000000001 02\n", argv[0]);
        return EXIT_FAILURE;
    }

    const char* seckey_hex = argv[1];
    const char* pubkey_hex = argv[2];

    if (!hex_to_bin(seckey_hex, seckey, 32)) {
        fprintf(stderr, "Error: Invalid private key hex (must be 64 hex chars)\n");
        return EXIT_FAILURE;
    }

    if (!secp256k1_ec_seckey_verify(ctx, seckey)) {
        fprintf(stderr, "Error: Invalid private key\n");
        return EXIT_FAILURE;
    }

    if (!hex_to_bin(pubkey_hex, pubkey, 33)) {
        fprintf(stderr, "Error: Invalid public key hex (must be 66 hex chars for compressed)\n");
        return EXIT_FAILURE;
    }

    if (!secp256k1_ec_pubkey_parse(ctx, &pk, pubkey, 33)) {
        fprintf(stderr, "Error: Invalid public key\n");
        return EXIT_FAILURE;
    }

    return_val = secp256k1_ecdh(ctx, shared_secret, &pk, seckey, NULL, NULL);
    if (!return_val) {
        fprintf(stderr, "Error: ECDH computation failed\n");
        return EXIT_FAILURE;
    }

    printf("shared_secret=");
    print_hex(shared_secret, 32);

    secp256k1_context_destroy(ctx);
    memset(seckey, 0, 32);
    memset(shared_secret, 0, 32);

    return EXIT_SUCCESS;
}
