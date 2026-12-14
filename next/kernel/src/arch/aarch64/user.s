// Running a program in user mode, EL0, and coming back when it's interrupted or does
// something it can't. See user.rs.

// Must match the layout of `Registers` in the `den` crate, which user.rs checks.
.equ USER_X30, 240
.equ USER_SP, 248
.equ USER_PC, 256
.equ USER_STATUS, 264

// What's on the kernel's stack while the program runs: x19 to x30, which the caller expects
// back, then where the program's registers go.
.equ KEPT_SIZE, 112
.equ KEPT_REGISTERS, 96

.section ".text.user", "ax"

// u64 enter_user(Registers*): runs it until an exception, returning which kind, as vectors.s
// numbers them. IRQs must be masked, as one here would overwrite ELR and SPSR.
.globl enter_user
enter_user:
    stp     x29, x30, [sp, #-KEPT_SIZE]!
    stp     x19, x20, [sp, #16]
    stp     x21, x22, [sp, #32]
    stp     x23, x24, [sp, #48]
    stp     x25, x26, [sp, #64]
    stp     x27, x28, [sp, #80]
    str     x0, [sp, #KEPT_REGISTERS]

    ldr     x1, [x0, #USER_SP]
    msr     sp_el0, x1
    ldr     x1, [x0, #USER_PC]
    msr     elr_el1, x1
    ldr     x1, [x0, #USER_STATUS]
    msr     spsr_el1, x1
    ldp     x2, x3, [x0, #16]
    ldp     x4, x5, [x0, #32]
    ldp     x6, x7, [x0, #48]
    ldp     x8, x9, [x0, #64]
    ldp     x10, x11, [x0, #80]
    ldp     x12, x13, [x0, #96]
    ldp     x14, x15, [x0, #112]
    ldp     x16, x17, [x0, #128]
    ldp     x18, x19, [x0, #144]
    ldp     x20, x21, [x0, #160]
    ldp     x22, x23, [x0, #176]
    ldp     x24, x25, [x0, #192]
    ldp     x26, x27, [x0, #208]
    ldp     x28, x29, [x0, #224]
    ldr     x30, [x0, #USER_X30]
    ldp     x0, x1, [x0]
    eret

// From vectors.s, with the kind in x1, and the program's x0 and x1 on the stack, above what
// `enter_user` left there. Returns to whoever called that.
.globl leave_user
leave_user:
    ldr     x0, [sp, #16 + KEPT_REGISTERS]
    stp     x2, x3, [x0, #16]
    stp     x4, x5, [x0, #32]
    stp     x6, x7, [x0, #48]
    stp     x8, x9, [x0, #64]
    stp     x10, x11, [x0, #80]
    stp     x12, x13, [x0, #96]
    stp     x14, x15, [x0, #112]
    stp     x16, x17, [x0, #128]
    stp     x18, x19, [x0, #144]
    stp     x20, x21, [x0, #160]
    stp     x22, x23, [x0, #176]
    stp     x24, x25, [x0, #192]
    stp     x26, x27, [x0, #208]
    stp     x28, x29, [x0, #224]
    str     x30, [x0, #USER_X30]
    ldp     x2, x3, [sp], #16
    stp     x2, x3, [x0]
    mrs     x2, sp_el0
    str     x2, [x0, #USER_SP]
    mrs     x2, elr_el1
    str     x2, [x0, #USER_PC]
    mrs     x2, spsr_el1
    str     x2, [x0, #USER_STATUS]

    mov     x0, x1
    ldp     x19, x20, [sp, #16]
    ldp     x21, x22, [sp, #32]
    ldp     x23, x24, [sp, #48]
    ldp     x25, x26, [sp, #64]
    ldp     x27, x28, [sp, #80]
    ldp     x29, x30, [sp], #KEPT_SIZE
    ret
