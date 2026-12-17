// The legacy DAA/DAS instructions require an x86 process. Capture all AL, CF, AF
// combinations on the same machine as the 64-bit test driver.
#include <cstdio>
#include <intrin.h>
int main() {
    int cpu[4] = {};
    __cpuid(cpu, 1);
    if (!(cpu[2] & (1 << 23))) return 2; // POPCNT
    __cpuidex(cpu, 7, 0);
    if (!(cpu[1] & (1 << 3))) return 3; // BMI1
    __cpuid(cpu, 0x80000001);
    if (!(cpu[2] & (1 << 5))) return 4; // LZCNT
    FILE *file = nullptr;
    if (fopen_s(&file, "decimal.bin", "wb")) return 5;
    for (int op = 0; op < 2; ++op) {
        for (unsigned i = 0; i < 1024; ++i) {
            unsigned seed = 0x12340000u | (i & 255);
            unsigned flags = ((i >> 8) & 1) | ((i >> 5) & 16);
            unsigned result, status;
            if (op == 0) {
                __asm {
                    mov eax, seed
                    push flags
                    popfd
                    daa
                    pushfd
                    pop status
                    mov result, eax
                }
            } else {
                __asm {
                    mov eax, seed
                    push flags
                    popfd
                    das
                    pushfd
                    pop status
                    mov result, eax
                }
            }
            if (!fwrite(&result, 4, 1, file) || !fwrite(&status, 4, 1, file)) return 6;
        }
    }
    return fclose(file);
}
